//! The message about the early test version. Each user sees it one time for each
//! version, and it stops by itself at version 1.0.0.

use std::fs;
use std::path::Path;

use crate::backend::data_folder;

/// The page where the user can report a problem.
pub const ISSUES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues");

pub const TITLE: &str = "This is an early test version";

pub const TEXT: &str = "Retract is not fully tested yet, so some things can go wrong. \
    The emails are real and go to real companies: read each email before you send it.\n\n\
    If you find a problem, please report it on GitHub. Everyone can read a report, so do not \
    put your personal data in it.";

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The name of the file that contains the last version with a closed message.
const FILE: &str = "early-test-notice";

/// True if the user did not see the message of this version.
pub fn must_show() -> bool {
    is_early(VERSION) && data_folder().is_ok_and(|folder| !was_closed(&folder))
}

/// Call this when the user closes the message.
pub fn closed() {
    // If this fails, the user sees the message again. That is not a problem.
    if let Ok(folder) = data_folder() {
        let _ = remember(&folder);
    }
}

/// True for "0.8.0" and "1.0.0-beta.1", but not for "1.0.0".
fn is_early(version: &str) -> bool {
    version.starts_with("0.") || version.contains('-')
}

fn was_closed(folder: &Path) -> bool {
    fs::read_to_string(folder.join(FILE)).is_ok_and(|version| version == VERSION)
}

fn remember(folder: &Path) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    fs::write(folder.join(FILE), VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_at_the_first_full_version() {
        assert!(is_early("0.8.0"));
        assert!(is_early("1.0.0-beta.1"));
        assert!(!is_early("1.0.0"));
        assert!(!is_early("1.2.10"));
    }

    #[test]
    fn shows_the_message_one_time_for_each_version() {
        let folder = std::env::temp_dir().join(format!("retract-notice-{}", std::process::id()));
        assert!(!was_closed(&folder));
        remember(&folder).unwrap();
        assert!(was_closed(&folder));
        // The file of an older version does not count.
        fs::write(folder.join(FILE), "0.0.1").unwrap();
        assert!(!was_closed(&folder));
        fs::remove_dir_all(folder).unwrap();
    }
}
