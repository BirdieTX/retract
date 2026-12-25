//! Changes the records file safely.
//!
//! The Python tool also writes this file, so we follow its rules:
//!
//! 1. Take the lock `state.lock`. Only one program at a time can have it.
//! 2. Read the file again, because it can be different now.
//! 3. Keep a copy of the old file as `state.bak`.
//! 4. Write a new file next to the old one, then rename it. A rename has no
//!    middle state: after a power failure, the old or the new file is there.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use serde_json::ser::{PrettyFormatter, Serializer};

use crate::error::{Error, Result};

/// Reads the file, runs `change`, and writes the result. If `change` gives an
/// error, the file stays as it is.
pub(crate) fn edit(path: &Path, change: impl FnOnce(&mut Value) -> Result<()>) -> Result<()> {
    // The lock ends when `_lock` goes out of scope at the end of the function.
    let _lock = lock(&path.with_extension("lock"))?;

    let old = fs::read(path).map_err(problem)?;
    let mut state: Value = serde_json::from_slice(&old)?;
    change(&mut state)?;

    replace(&path.with_extension("bak"), &old).map_err(problem)?;
    replace(path, &to_bytes(&state)?).map_err(problem)
}

/// A file problem is not a lost connection, so do not use `Error::Io`. That
/// error tells the user to start the back end again.
fn problem(error: io::Error) -> Error {
    Error::Refused(format!("Cannot change the records: {error}"))
}

fn lock(path: &Path) -> Result<File> {
    // Windows does not lock a file that is open only for "append", so ask for
    // "read" too.
    let file = private(OpenOptions::new().read(true).append(true).create(true))
        .open(path)
        .map_err(problem)?;
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if Instant::now() < end => {
                thread::sleep(Duration::from_millis(200));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(Error::Refused(
                    "A different program uses the records. Try again later.".into(),
                ));
            }
            Err(TryLockError::Error(error)) => return Err(problem(error)),
        }
    }
}

/// Writes a new file and gives it the name `path`.
fn replace(path: &Path, content: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension(format!("retract-{}", std::process::id()));
    let result = write_new(&temporary, content).and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        // Do not leave a part of a file. The first error is the important one.
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_new(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file =
        private(OpenOptions::new().write(true).create(true).truncate(true)).open(path)?;
    file.write_all(content)?;
    // Wait until the data is on the disk, not only in memory.
    file.sync_all()
}

/// Only the user can read a file that we make.
fn private(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

/// The same layout as the Python tool: one space for each level.
fn to_bytes(state: &Value) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let format = PrettyFormatter::with_indent(b" ");
    state.serialize(&mut Serializer::with_formatter(&mut bytes, format))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// Makes a folder with a small records file.
    fn records(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("retract-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("state.json");
        fs::write(&path, "{\n \"b\": 1,\n \"a\": \"ë\"\n}").unwrap();
        path
    }

    #[test]
    fn keeps_the_old_file_as_a_copy() {
        let path = records("copy");
        let old = fs::read(&path).unwrap();
        edit(&path, |state| {
            state["b"] = 2.into();
            Ok(())
        })
        .unwrap();
        let new = fs::read_to_string(&path).unwrap();
        assert_eq!(new, "{\n \"b\": 2,\n \"a\": \"ë\"\n}");
        assert_eq!(fs::read(path.with_extension("bak")).unwrap(), old);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn an_error_changes_nothing() {
        let path = records("error");
        let old = fs::read(&path).unwrap();
        let result = edit(&path, |state| {
            state["b"] = 2.into();
            Err(Error::Refused("no".into()))
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), old);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn waits_for_the_lock() {
        let path = records("lock");
        let other = lock(&path.with_extension("lock")).unwrap();
        let start = Instant::now();
        let holder = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(other);
        });
        edit(&path, |_| Ok(())).unwrap();
        assert!(start.elapsed() >= Duration::from_millis(300));
        holder.join().unwrap();
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
