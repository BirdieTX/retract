//! Starts the Python tool, sends it requests, and stops it.

use std::env;
use std::fs;
use std::io::{self, BufReader};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

use crate::brokers::{Download, SearchResult};
use crate::details::Details;
use crate::error::{Error, Result};
use crate::letters::Letter;
use crate::requests::{LateCheck, Reply, Request};
use crate::rpc::Client;
use crate::state::{self, StateFile};
use crate::status::Status;
use crate::{bundle, file, letters};

/// A folder with a different copy of the Python package. Normally this variable
/// is not set, and we use the copy that is inside our program. It is for
/// developers, and for packages that must supply their own copy.
const BACKEND_DIR: &str = "RETRACT_BACKEND_DIR";

/// Which records the tool uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Separate records in `data_dir`. Retract cannot use mail in this mode.
    Test { data_dir: PathBuf },
    /// The real records of the user.
    Real,
}

impl Mode {
    /// Test mode with the default folder.
    pub fn test() -> Result<Self> {
        Ok(Mode::Test {
            data_dir: data_folder()?.join("test-data"),
        })
    }

    /// The file where the tool keeps its records.
    fn state_file(&self) -> Result<PathBuf> {
        let folder = match self {
            Mode::Test { data_dir } => data_dir.clone(),
            Mode::Real => match env::var_os("FDB_HOME") {
                Some(folder) => PathBuf::from(folder),
                None => env::home_dir()
                    .ok_or(Error::NoDataFolder)?
                    .join(".fuck_data_brokers"),
            },
        };
        Ok(folder.join("state.json"))
    }
}

/// The folder of Retract itself, for example `~/.local/share/retract`.
fn data_folder() -> Result<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| env::home_dir().map(|home| home.join(".local/share")))
    };
    Ok(base.ok_or(Error::NoDataFolder)?.join("retract"))
}

/// A running Python tool. When this value goes out of scope, the tool stops.
pub struct Backend {
    child: Child,
    // `Option`, so that `drop` can take the client out and close its pipes.
    client: Option<Client<BufReader<ChildStdout>, ChildStdin>>,
    mode: Mode,
}

impl Backend {
    pub fn start(mode: Mode) -> Result<Self> {
        let mut command = command()?;
        apply_mode(&mut command, &mode);

        let mut child = command
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|source| Error::Start {
                program: command.get_program().to_string_lossy().into_owned(),
                source,
            })?;

        // `take` moves the pipes out of `child`. We asked for both pipes
        // above, so they are always there.
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");

        let mut backend = Backend {
            child,
            client: Some(Client::new(BufReader::new(stdout), stdin)),
            mode,
        };
        backend.client().initialize()?;
        Ok(backend)
    }

    /// Where things stand: the user, the brokers and the requests.
    pub fn status(&mut self) -> Result<Status> {
        let answer = self.call("fdb_status", json!({}))?;
        Ok(serde_json::from_value(answer)?)
    }

    /// Reads the records of the tool. Before the first request there are none.
    fn read_state(&self) -> Result<StateFile> {
        match fs::read_to_string(self.mode.state_file()?) {
            Ok(text) => Ok(serde_json::from_str(&text)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(StateFile::default()),
            Err(error) => Err(error.into()),
        }
    }

    /// The saved details of the user, or `None` before the first setup.
    pub fn details(&self) -> Result<Option<Details>> {
        Ok(self.read_state()?.profile)
    }

    /// Saves the details. The tool checks them and can refuse them.
    pub fn save_details(&mut self, details: &Details) -> Result<()> {
        self.call("fdb_setup", details.to_arguments())?;
        Ok(())
    }

    /// Downloads the broker list. This can take a minute, so do not call it
    /// from the thread that draws the window.
    pub fn download_brokers(&mut self) -> Result<Download> {
        let answer = self.call("fdb_import_brokers", json!({}))?;
        Ok(serde_json::from_value(answer)?)
    }

    /// Finds brokers by name. An empty text finds all of them, but the tool
    /// sends no more than 50 at a time.
    pub fn find_brokers(&mut self, text: &str) -> Result<SearchResult> {
        let answer = self.call("fdb_find_brokers", json!({ "text": text }))?;
        Ok(serde_json::from_value(answer)?)
    }

    /// Writes up to `limit` letters to brokers that do not have one yet. Gives
    /// the number of new letters. This sends nothing.
    pub fn write_letters(&mut self, limit: u32) -> Result<u64> {
        // The tool takes text only.
        let arguments = json!({ "limit": limit.to_string() });
        let answer = self.call("fdb_write_letters", arguments)?;
        Ok(answer["written"].as_u64().unwrap_or(0))
    }

    /// The letters that are written but not sent.
    pub fn unsent_letters(&self) -> Result<Vec<Letter>> {
        Ok(self.read_state()?.unsent_letters())
    }

    /// Records that the user sent this letter. The time that the broker has
    /// to answer starts now.
    pub fn mark_sent(&mut self, letter: &Letter) -> Result<()> {
        self.call("fdb_mark_sent", json!({ "refs": letter.mark() }))?;
        Ok(())
    }

    /// The requests that were sent, with the newest first.
    pub fn sent_requests(&self) -> Result<Vec<Request>> {
        Ok(self.read_state()?.sent_requests())
    }

    /// Records that the user did not send this letter after all.
    ///
    /// The tool cannot do this, so we change its file. `&mut self` makes sure
    /// that our own Python process does not work at the same time.
    pub fn undo_sent(&mut self, reference: &str) -> Result<()> {
        file::edit(&self.mode.state_file()?, |state| {
            state::undo_sent(state, reference)
        })
    }

    /// Moves a request to the removed ones. The broker gets no new letter and
    /// no reminder while the request is there.
    pub fn remove_request(&mut self, reference: &str) -> Result<()> {
        file::edit(&self.mode.state_file()?, |state| {
            state::remove_request(state, reference)
        })
    }

    /// The requests that the user removed, with the newest first.
    pub fn removed_requests(&self) -> Result<Vec<Request>> {
        Ok(self.read_state()?.removed_requests())
    }

    /// Puts a removed request back.
    pub fn restore_request(&mut self, reference: &str) -> Result<()> {
        file::edit(&self.mode.state_file()?, |state| {
            state::restore_request(state, reference)
        })
    }

    /// Deletes a removed request. Nothing can bring it back, and the broker is
    /// then the same as one that never got a letter.
    pub fn delete_removed(&mut self, reference: &str) -> Result<()> {
        file::edit(&self.mode.state_file()?, |state| {
            state::delete_removed(state, reference)
        })
    }

    /// Reads the reply of a broker, records it, and writes an answer if one is
    /// necessary. All of this occurs on this computer.
    pub fn read_reply(&mut self, reference: &str, text: &str) -> Result<Reply> {
        let arguments = json!({ "ref": reference, "text": text });
        let answer = self.call("fdb_read_reply", arguments)?;
        Ok(serde_json::from_value(answer)?)
    }

    /// Writes a reminder for each broker that is late, and lists the brokers
    /// that the user can report. This sends nothing.
    pub fn check_late(&mut self) -> Result<LateCheck> {
        let answer = self.call("fdb_chase", json!({}))?;
        Ok(serde_json::from_value(answer)?)
    }

    /// A link that opens this letter in the mail app of the user.
    ///
    /// In test mode the mail is for the user, not for the broker. Then a click
    /// on "Send" in the mail app cannot reach a real company.
    pub fn mail_link(&self, letter: &Letter) -> Result<String> {
        let to = match &self.mode {
            Mode::Real => letter.to.clone(),
            Mode::Test { .. } => self.details()?.unwrap_or_default().email,
        };
        Ok(letters::mail_link(&to, &letter.subject))
    }

    /// Every request goes through this function. It is private, so a
    /// frontend cannot go around the test mode check.
    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        if matches!(self.mode, Mode::Test { .. }) && uses_mail(tool, &arguments) {
            return Err(Error::BlockedInTestMode(tool.to_string()));
        }
        self.client().call_tool(tool, arguments)
    }

    fn client(&mut self) -> &mut Client<BufReader<ChildStdout>, ChildStdin> {
        self.client.as_mut().expect("the client exists until drop")
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        // The tool stops by itself when its input closes.
        drop(self.client.take());
        // `wait` cleans up the process. Nobody can use an error here.
        let _ = self.child.wait();
    }
}

/// The command that starts the tool, before we add the arguments.
fn command() -> Result<Command> {
    let mut command = Command::new(if cfg!(windows) { "python" } else { "python3" });
    command
        .args(["-m", "fuck_data_brokers"])
        .env("PYTHONPATH", package_folder()?)
        // Do not load Python files from the current folder.
        .env("PYTHONSAFEPATH", "1")
        // Windows can use an older text encoding for pipes. We always send UTF-8.
        .env("PYTHONUTF8", "1");
    Ok(command)
}

/// The folder that contains the Python package.
fn package_folder() -> Result<PathBuf> {
    if let Some(folder) = env::var_os(BACKEND_DIR).map(PathBuf::from) {
        // Python would only say "No module named ...", so check first.
        if folder.join("fuck_data_brokers").is_dir() {
            return Ok(folder);
        }
        return Err(Error::Start {
            program: folder.display().to_string(),
            source: io::Error::other(format!(
                "{BACKEND_DIR} is set, but its folder is not correct"
            )),
        });
    }
    let parent = data_folder()?.join("backend");
    bundle::unpack(&parent).map_err(|source| Error::Start {
        program: parent.display().to_string(),
        source,
    })
}

fn apply_mode(command: &mut Command, mode: &Mode) {
    if let Mode::Test { data_dir } = mode {
        // The tool reads mail passwords and settings from FDB_ variables.
        for (name, _) in env::vars_os() {
            if name.to_string_lossy().starts_with("FDB_") {
                command.env_remove(name);
            }
        }
        command.env("FDB_HOME", data_dir);
    }
}

/// True for the requests that send mail or read the mailbox.
fn uses_mail(tool: &str, arguments: &Value) -> bool {
    match tool {
        "fdb_send" | "fdb_check_inbox" => true,
        "fdb_optout_all" => arguments["action"] == "send",
        "fdb_routine" => !arguments["read_inbox"].is_null(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_which_requests_use_mail() {
        assert!(uses_mail("fdb_send", &json!({})));
        assert!(uses_mail("fdb_check_inbox", &json!({})));
        assert!(uses_mail("fdb_optout_all", &json!({ "action": "send" })));
        assert!(uses_mail("fdb_routine", &json!({ "read_inbox": "yes" })));

        assert!(!uses_mail("fdb_status", &json!({})));
        assert!(!uses_mail(
            "fdb_optout_all",
            &json!({ "action": "preview" })
        ));
        assert!(!uses_mail("fdb_routine", &json!({})));
    }

    #[test]
    fn test_mode_uses_its_own_folder() {
        let mut command = Command::new("example");
        let data_dir = PathBuf::from("/tmp/example");
        apply_mode(&mut command, &Mode::Test { data_dir });
        let home = command.get_envs().find(|(name, _)| *name == "FDB_HOME");
        assert_eq!(home.unwrap().1.unwrap(), "/tmp/example");
    }

    #[test]
    fn real_mode_changes_nothing() {
        let mut command = Command::new("example");
        apply_mode(&mut command, &Mode::Real);
        assert_eq!(command.get_envs().count(), 0);
    }

    #[test]
    fn test_mode_stops_a_send() {
        let data_dir = env::temp_dir().join(format!("retract-send-{}", std::process::id()));
        let mode = Mode::Test {
            data_dir: data_dir.clone(),
        };
        let result = Backend::start(mode).unwrap().call("fdb_send", json!({}));
        assert!(matches!(result, Err(Error::BlockedInTestMode(_))));
        let _ = std::fs::remove_dir_all(data_dir);
    }
}
