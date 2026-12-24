//! Starts the Python tool, sends it requests, and stops it.

use std::env;
use std::io::BufReader;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::rpc::Client;
use crate::status::Status;

/// The folder that contains the Python package. When this variable is not
/// set, we use the `fuck-data-brokers` command from the system.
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
        let base = if cfg!(windows) {
            env::var_os("LOCALAPPDATA").map(PathBuf::from)
        } else {
            env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .or_else(|| env::home_dir().map(|home| home.join(".local/share")))
        };
        let base = base.ok_or(Error::NoDataFolder)?;
        Ok(Mode::Test {
            data_dir: base.join("retract").join("test-data"),
        })
    }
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
        let mut command = command();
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
fn command() -> Command {
    let mut command = match env::var_os(BACKEND_DIR) {
        Some(dir) => {
            let mut python = Command::new(if cfg!(windows) { "python" } else { "python3" });
            python
                .args(["-m", "fuck_data_brokers"])
                .env("PYTHONPATH", dir)
                // Do not load Python files from the current folder.
                .env("PYTHONSAFEPATH", "1");
            python
        }
        None => Command::new("fuck-data-brokers"),
    };
    // Windows can use an older text encoding for pipes. We always send UTF-8.
    command.env("PYTHONUTF8", "1");
    command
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
    #[ignore = "needs the back end: run scripts/get-backend.sh first"]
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
