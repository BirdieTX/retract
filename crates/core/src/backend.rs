//! Starts the Python tool, sends it requests, and stops it.

use std::env;
use std::fs;
use std::io::{self, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

use crate::brokers::{Download, SearchResult};
use crate::details::Details;
use crate::error::{Error, Result};
use crate::forms::{self, Form};
use crate::letters::{Delivery, Letter, SendInfo};
use crate::mail::{MailAccount, MailInfo, Provider};
use crate::requests::{FoundReply, LateCheck, Reply, Request};
use crate::rpc::Client;
use crate::state::{self, StateFile};
use crate::status::Status;
use crate::{bundle, file};

/// A folder with a different copy of the Python package. Normally this variable
/// is not set, and we use the copy that is inside our program. It is for
/// developers, and for packages that must supply their own copy.
const BACKEND_DIR: &str = "RETRACT_BACKEND_DIR";

/// Sends one email. See the file for the reason.
const SEND_ONE: &str = include_str!("send_one.py");

/// Writes one email. See the file for the reason.
const WRITE_ONE: &str = include_str!("write_one.py");

/// The folder of Retract itself, for example `~/.local/share/retract`.
pub(crate) fn data_folder() -> Result<PathBuf> {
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
    /// The folder with the records and the drafts.
    data_dir: PathBuf,
    /// The mail account that this Python process has. We get it from the
    /// password manager only when the user wants to use mail.
    account: Option<MailAccount>,
}

impl Backend {
    /// Starts the tool with the records of the user.
    pub fn open() -> Result<Self> {
        Self::start(data_folder()?.join("data"))
    }

    /// Starts the tool with the records in `data_dir`.
    pub fn start(data_dir: PathBuf) -> Result<Self> {
        Self::start_with(data_dir, None)
    }

    fn start_with(data_dir: PathBuf, account: Option<MailAccount>) -> Result<Self> {
        let mut command = python(&data_dir)?;
        command.args(["-m", "fuck_data_brokers"]);
        if let Some(account) = &account {
            apply_account(&mut command, account);
        }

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
            data_dir,
            account,
        };
        backend.client().initialize()?;
        Ok(backend)
    }

    /// Starts Python again with a different mail account. The tool reads the
    /// password only from its environment, and that cannot change later.
    fn restart_with(&mut self, account: Option<MailAccount>) -> Result<()> {
        // The old value goes out of scope here, and `drop` stops the old Python.
        *self = Self::start_with(self.data_dir.clone(), account)?;
        Ok(())
    }

    /// The file where the tool keeps its records.
    fn state_file(&self) -> PathBuf {
        self.data_dir.join("state.json")
    }

    /// Where things stand: the user, the brokers and the requests.
    pub fn status(&mut self) -> Result<Status> {
        let answer = self.call("fdb_status", json!({}))?;
        Ok(serde_json::from_value(answer)?)
    }

    /// Reads the records of the tool. Before the first request there are none.
    fn read_state(&self) -> Result<StateFile> {
        match fs::read_to_string(self.state_file()) {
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
        // A password is only for one address. Do not use it for a new one.
        if self
            .account
            .as_ref()
            .is_some_and(|account| !account.email.eq_ignore_ascii_case(details.email.trim()))
        {
            self.restart_with(None)?;
        }
        Ok(())
    }

    /// The email address of the user, and if Retract has its password.
    pub fn mail_info(&self) -> Result<MailInfo> {
        let email = self.email()?;
        Ok(MailInfo {
            provider: Provider::of(&email),
            connected: MailAccount::load(&email)?.is_some(),
            email,
        })
    }

    /// Connects to the mailbox. If that works, this saves the password in the
    /// password manager. The connection also reads the replies that are there.
    pub fn connect_mail(
        &mut self,
        password: &str,
        smtp: &str,
        imap: &str,
    ) -> Result<Vec<FoundReply>> {
        let account = MailAccount::new(&self.email()?, password, smtp, imap)?;
        let old = self.account.take();
        self.restart_with(Some(account.clone()))?;
        match self.read_mailbox() {
            Ok(found) => {
                account.save()?;
                Ok(found)
            }
            Err(error) => {
                // Go back to the account that worked before.
                self.restart_with(old)?;
                Err(error)
            }
        }
    }

    /// Deletes the password from the password manager.
    pub fn disconnect_mail(&mut self) -> Result<()> {
        MailAccount::delete(&self.email()?)?;
        self.restart_with(None)
    }

    /// Reads the replies of the brokers from the mailbox and records them. This
    /// does not change the mailbox, and it does not mark a mail as read.
    pub fn check_replies(&mut self) -> Result<Vec<FoundReply>> {
        self.load_account()?;
        self.read_mailbox()
    }

    /// Gets the account from the password manager, if this did not occur yet.
    fn load_account(&mut self) -> Result<MailAccount> {
        if let Some(account) = &self.account {
            return Ok(account.clone());
        }
        let account = MailAccount::load(&self.email()?)?.ok_or_else(|| {
            Error::Refused(
                "Connect your email account first. You can do this on the Your details page."
                    .into(),
            )
        })?;
        self.restart_with(Some(account.clone()))?;
        Ok(account)
    }

    fn read_mailbox(&mut self) -> Result<Vec<FoundReply>> {
        let mut answer = self.call("fdb_check_inbox", json!({}))?;
        Ok(serde_json::from_value(answer["replies"].take())?)
    }

    fn email(&self) -> Result<String> {
        match self.details()? {
            Some(details) => Ok(details.email),
            None => Err(Error::Refused("Enter your details first.".into())),
        }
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
        let mut found: SearchResult = serde_json::from_value(answer)?;
        // The answer does not say these things, but the records do.
        let state = self.read_state()?;
        let removed = state.removed_requests();
        let elsewhere = state.brokers_elsewhere();
        for broker in &mut found.brokers {
            broker.removed = removed.iter().any(|request| request.broker == broker.name);
            broker.elsewhere = elsewhere.contains(broker.name.as_str());
        }
        Ok(found)
    }

    /// Writes a letter to the broker with this full name. This sends nothing.
    pub fn write_letter(&mut self, broker: &str) -> Result<()> {
        self.write_one(broker, false)
    }

    /// Writes the text for the website form of the broker with this full name.
    pub fn write_form(&mut self, broker: &str) -> Result<()> {
        self.write_one(broker, true)
    }

    fn write_one(&mut self, broker: &str, form: bool) -> Result<()> {
        // The tool answers with one of its commands if there are no details.
        self.email()?;
        let command = python(&self.data_dir)?;
        let input = json!({ "broker": broker, "form": form });
        let answer = run_script(command, WRITE_ONE, &input)?.ok_or(Error::Stopped)?;
        if answer["written"] != 1 {
            return Err(Error::Refused(format!(
                "Retract cannot write to {broker}. Search for it again to see the reason."
            )));
        }
        Ok(())
    }

    /// The website forms that the user did not submit yet.
    pub fn forms(&mut self) -> Result<Vec<Form>> {
        // The tool writes new texts each time that it lists the forms. No broker
        // has this name, so it writes none here.
        self.ask_forms(json!({ "match": "(no broker has this name)" }))
    }

    /// Writes the text for each broker that has only a website form. Gives the
    /// number of new ones.
    pub fn find_forms(&mut self) -> Result<usize> {
        self.email()?;
        let before = self.forms()?.len();
        // This is the largest number that the tool takes.
        let after = self.ask_forms(json!({ "limit": "500" }))?.len();
        Ok(after.saturating_sub(before))
    }

    fn ask_forms(&mut self, arguments: Value) -> Result<Vec<Form>> {
        if self.details()?.is_none() {
            return Ok(Vec::new());
        }
        let mut answer = self.call("fdb_forms", arguments)?;
        let answers: Vec<forms::Answer> = serde_json::from_value(answer["forms"].take())?;
        let forms = answers.into_iter().filter_map(forms::Answer::into_form);
        let mut forms: Vec<Form> = forms.collect();
        forms.sort_by_key(|form| form.broker.to_lowercase());
        Ok(forms)
    }

    /// Records that the user submitted this form. The time that the broker has
    /// to answer starts now.
    pub fn mark_submitted(&mut self, form: &str) -> Result<()> {
        self.call("fdb_mark_sent", json!({ "refs": form }))?;
        Ok(())
    }

    /// Records that this form wants an identity document. The tool then
    /// continues by email if it can, or says where the user can complain.
    pub fn refuse_id(&mut self, form: &str) -> Result<Reply> {
        let answer = self.call("fdb_form_demands_id", json!({ "ref": form }))?;
        Ok(serde_json::from_value(answer)?)
    }

    /// Skips the broker with this full name: it gets no new letter. A first
    /// letter that is written but not sent is deleted.
    pub fn skip_broker(&mut self, broker: &str) -> Result<()> {
        file::edit(&self.state_file(), |state| {
            state::skip_broker(state, broker)
        })
    }

    /// Ends the skip for the broker with this full name.
    pub fn stop_skipping(&mut self, broker: &str) -> Result<()> {
        file::edit(&self.state_file(), |state| {
            state::stop_skipping(state, broker)
        })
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
        file::edit(&self.state_file(), |state| {
            state::undo_sent(state, reference)
        })
    }

    /// Moves a request to the removed ones. The broker gets no new letter and
    /// no reminder while the request is there.
    pub fn remove_request(&mut self, reference: &str) -> Result<()> {
        file::edit(&self.state_file(), |state| {
            state::remove_request(state, reference)
        })
    }

    /// The requests that the user removed, with the newest first.
    pub fn removed_requests(&self) -> Result<Vec<Request>> {
        Ok(self.read_state()?.removed_requests())
    }

    /// Puts a removed request back.
    pub fn restore_request(&mut self, reference: &str) -> Result<()> {
        file::edit(&self.state_file(), |state| {
            state::restore_request(state, reference)
        })
    }

    /// Deletes a removed request. Nothing can bring it back, and the broker is
    /// then the same as one that never got a letter.
    pub fn delete_removed(&mut self, reference: &str) -> Result<()> {
        file::edit(&self.state_file(), |state| {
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

    /// What the user must know before a letter goes out.
    pub fn send_info(&self) -> Result<SendInfo> {
        let from = self.email()?;
        Ok(SendInfo {
            // If there is a problem with the password manager, the user can
            // continue with an email app.
            direct: matches!(MailAccount::load(&from), Ok(Some(_))),
            from,
        })
    }

    /// Sends one letter to the broker through the mail account of the user, and
    /// records it. This cannot be undone, so ask the user first.
    pub fn send(&mut self, letter: &Letter) -> Result<Delivery> {
        let account = self.load_account()?;
        send_one(&self.data_dir, &account, letter, SEND_ONE)
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value> {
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

/// Sends one letter. In the app, `script` is always [`SEND_ONE`].
fn send_one(
    data_dir: &Path,
    account: &MailAccount,
    letter: &Letter,
    script: &str,
) -> Result<Delivery> {
    let mut command = python(data_dir)?;
    apply_account(&mut command, account);
    let wanted = json!({
        "ref": letter.reference,
        "label": letter.label.as_deref().unwrap_or("request"),
        "to": letter.to,
        "subject": letter.subject,
        "body": letter.body,
    });
    let answer = run_script(command, script, &wanted)?.ok_or_else(|| {
        Error::Refused(
            "The back end stopped while it sent the email. Look in the Sent folder of your \
             email account before you try again."
                .into(),
        )
    })?;
    match answer["sent"][0].as_str() {
        // The tool writes "req-1a2b3c4d (bounced: ... does not exist)".
        Some(text) if text.contains("(bounced: ") => Ok(Delivery::NoSuchAddress),
        Some(_) => Ok(Delivery::Sent),
        None => Err(Error::Refused("The email was not sent.".into())),
    }
}

/// Runs one of our small scripts in a new Python process. Gives `None` if the
/// script stopped before it answered.
fn run_script(mut command: Command, script: &str, input: &Value) -> Result<Option<Value>> {
    let mut child = command
        .args(["-c", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|source| Error::Start {
            program: command.get_program().to_string_lossy().into_owned(),
            source,
        })?;
    // `stdin` goes out of scope at the end of this line. That closes the pipe,
    // and Python knows that it has all the data.
    let written = child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(input.to_string().as_bytes());
    let output = child.wait_with_output()?;

    // The answer is the last line. The tool can print other text before it.
    let text = String::from_utf8_lossy(&output.stdout);
    let Some(last) = text.lines().last() else {
        return Ok(None);
    };
    written?;
    let answer: Value = serde_json::from_str(last)?;
    match answer["error"].as_str() {
        Some(problem) => Err(Error::Refused(problem.to_string())),
        None => Ok(Some(answer)),
    }
}

/// The command that starts Python, before we add the arguments.
fn python(data_dir: &Path) -> Result<Command> {
    let mut command = Command::new(python_program());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: without this, Windows opens a black window for Python.
        command.creation_flags(0x0800_0000);
        // Our window has no console, so there is no place for error messages.
        command.stderr(Stdio::null());
    }
    // The tool reads mail passwords and settings from FDB_ variables. Retract
    // has its own settings, so do not let the two mix.
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with("FDB_") {
            command.env_remove(name);
        }
    }
    command
        .env("FDB_HOME", data_dir)
        .env("PYTHONPATH", package_folder()?)
        // Do not load Python files from the current folder.
        .env("PYTHONSAFEPATH", "1")
        // Windows can use an older text encoding for pipes. We always send UTF-8.
        .env("PYTHONUTF8", "1");
    Ok(command)
}

/// Linux always has Python. The Windows version of Retract brings its own, in a
/// folder next to the program.
fn python_program() -> PathBuf {
    if cfg!(not(windows)) {
        return "python3".into();
    }
    let own = env::current_exe().map(|path| path.with_file_name("python").join("python.exe"));
    match own {
        Ok(own) if own.is_file() => own,
        // A developer build has no such folder, so use the installed Python.
        _ => "python".into(),
    }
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

/// Gives the mail account to the tool.
fn apply_account(command: &mut Command, account: &MailAccount) {
    command
        .env("FDB_IMAP_HOST", &account.imap)
        .env("FDB_IMAP_PASS", &account.password)
        .env("FDB_SMTP_HOST", &account.smtp)
        .env("FDB_SMTP_PASS", &account.password);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Python code that runs before `SEND_ONE` in the test below. It replaces
    /// the connection to the mail server, so nothing goes to the network.
    const FALSE_SERVER: &str = r#"
import os, smtplib
class Server:
    def __init__(self, host, port, **options): self.host = host
    def __enter__(self): return self
    def __exit__(self, *problem): pass
    def starttls(self, context): pass
    def login(self, user, password):
        if password != 'good': raise smtplib.SMTPAuthenticationError(535, b'no')
    def send_message(self, message):
        with open(os.path.join(os.environ['FDB_HOME'], 'mails'), 'a', newline='') as mails:
            mails.write(' '.join([self.host, message['From'], message['To']]) + '\n')
        if message['To'] == os.environ.get('NO_SUCH'): return {message['To']: (550, b'unknown')}
smtplib.SMTP = smtplib.SMTP_SSL = Server
"#;

    #[test]
    fn sends_only_the_letter_that_the_user_selected() {
        let data_dir = env::temp_dir().join(format!("retract-one-{}", std::process::id()));
        let mut backend = Backend::start(data_dir.clone()).unwrap();
        let details = Details {
            name: "Zoë Tester".into(),
            email: "me@gmail.com".into(),
            place: "texas".into(),
            ..Details::default()
        };
        backend.save_details(&details).unwrap();
        backend.download_brokers().unwrap();
        backend.write_letters(4).unwrap();

        // One letter is sent and has an answer that waits. So there are two
        // kinds of letters: one answer and three first letters.
        let first = backend.unsent_letters().unwrap().remove(0);
        backend.mark_sent(&first).unwrap();
        let text = "Please send a copy of your passport to verify your identity.";
        backend.read_reply(&first.reference, text).unwrap();
        let waiting = backend.unsent_letters().unwrap();
        assert_eq!(waiting.len(), 4);
        let is_answer = |letter: &&Letter| letter.label.is_some();
        let answer = waiting.iter().find(is_answer).unwrap();
        let new: Vec<&Letter> = waiting.iter().filter(|l| !is_answer(l)).collect();

        let script = format!("{FALSE_SERVER}\n{SEND_ONE}");
        let account = |password| {
            MailAccount::new("me@gmail.com", password, "", "")
                .ok()
                .unwrap()
        };
        let send = |letter, password| send_one(&data_dir, &account(password), letter, &script);
        let mails = || fs::read_to_string(data_dir.join("mails")).unwrap_or_default();

        // A wrong password, or a letter that changed: nothing goes out.
        let changed = Letter {
            body: "different".into(),
            ..new[1].clone()
        };
        assert!(matches!(send(new[1], "bad"), Err(Error::Refused(_))));
        assert!(matches!(send(&changed, "good"), Err(Error::Refused(_))));
        assert_eq!(mails(), "");
        assert_eq!(backend.unsent_letters().unwrap(), waiting);

        // The second letter goes out, and only that one.
        assert_eq!(send(new[1], "good").unwrap(), Delivery::Sent);
        let line = |letter: &Letter| format!("smtp.gmail.com me@gmail.com {}\n", letter.to);
        assert_eq!(mails(), line(new[1]));
        let left = backend.unsent_letters().unwrap();
        assert_eq!(left.len(), 3);
        assert!(!left.contains(new[1]));
        // It did go out, so the user cannot say that it did not.
        let sent = backend.sent_requests().unwrap();
        let sent = sent.iter().find(|r| r.reference == new[1].reference);
        assert!(!sent.unwrap().can_undo);
        // A second click does not send it again.
        assert!(send(new[1], "good").is_err());
        assert_eq!(mails(), line(new[1]));

        // The answer goes out alone too.
        assert_eq!(send(answer, "good").unwrap(), Delivery::Sent);
        assert_eq!(mails(), line(new[1]) + &line(answer));
        assert_eq!(backend.unsent_letters().unwrap().len(), 2);

        // The mail server says that the address does not exist.
        let script = format!(
            "import os; os.environ['NO_SUCH'] = '{}'\n{script}",
            new[0].to
        );
        let result = send_one(&data_dir, &account("good"), new[0], &script);
        assert_eq!(result.unwrap(), Delivery::NoSuchAddress);
        assert_eq!(backend.unsent_letters().unwrap().len(), 1);

        drop(backend);
        fs::remove_dir_all(data_dir).unwrap();
    }
}
