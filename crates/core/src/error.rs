//! The error type of this library.

use std::fmt;
use std::io;

/// Everything that can go wrong. Each variant is one kind of problem, so a
/// frontend can use `match` to select what it shows.
#[derive(Debug)]
pub enum Error {
    /// The Python tool did not start.
    Start { program: String, source: io::Error },
    /// Reading from or writing to the tool failed.
    Io(io::Error),
    /// The tool stopped before it answered.
    Stopped,
    /// The tool sent text that is not the JSON we expected.
    BadAnswer(serde_json::Error),
    /// The tool understood the request and refused it. The text is for the user.
    Refused(String),
    /// Test mode does not let this tool run, because it sends mail.
    BlockedInTestMode(String),
    /// We cannot find a folder for the test data.
    NoDataFolder,
}
// Five of these seven errors exist because we asked a snake for JSON.

/// A shorter name for the results in this library.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// True when the Python process is gone. Then the only way to continue is
    /// to start it again.
    pub fn is_disconnected(&self) -> bool {
        matches!(self, Error::Start { .. } | Error::Io(_) | Error::Stopped)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Start { program, source } => {
                write!(f, "Cannot start the back end ({program}): {source}")?;
                // The back end is inside Retract, but Python is not.
                if source.kind() == io::ErrorKind::NotFound && program.starts_with("python") {
                    write!(
                        f,
                        "\n\nRetract needs Python 3, and your computer does not have it. \
                         Install Python 3, then try again."
                    )?;
                }
                Ok(())
            }
            Error::Io(source) => write!(f, "Lost contact with the back end: {source}"),
            Error::Stopped => write!(f, "The back end stopped before it answered."),
            Error::BadAnswer(source) => {
                write!(f, "The back end sent an unexpected answer: {source}")
            }
            Error::Refused(reason) => write!(f, "{reason}"),
            Error::BlockedInTestMode(tool) => {
                write!(
                    f,
                    "Test mode does not permit {tool}, because it sends mail."
                )
            }
            Error::NoDataFolder => write!(f, "Cannot find your home folder."),
        }
    }
}

impl std::error::Error for Error {}

// These two let the `?` operator change a library error into our own error.
impl From<io::Error> for Error {
    fn from(source: io::Error) -> Self {
        Error::Io(source)
    }
}

impl From<serde_json::Error> for Error {
    fn from(source: serde_json::Error) -> Self {
        Error::BadAnswer(source)
    }
}
