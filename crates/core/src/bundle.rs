//! The Python back end that is inside the Retract program.
//!
//! The user does not install the back end. The compiler puts the file
//! `bundled/backend.whl` into the program, and Retract unpacks it into its data
//! folder at each start. If the files are already there and correct, this only
//! reads them.
//!
//! `scripts/update-backend.sh` replaces the file with a different version.

use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use zip::ZipArchive;

/// The complete file, as bytes. A `.whl` file is a zip archive.
static ARCHIVE: &[u8] = include_bytes!("../bundled/backend.whl");

/// The version of the back end, for example "1.0.0.post202612241110".
pub fn version() -> &'static str {
    include_str!("../bundled/VERSION").trim()
}

/// The license of the back end. Its authors require that we give this text to
/// each user, so the "About" window shows it.
pub fn license() -> String {
    let mut text = String::new();
    let name = format!("fuck_data_brokers-{}.dist-info/licenses/LICENSE", version());
    let mut archive = ZipArchive::new(Cursor::new(ARCHIVE)).expect("the archive is correct");
    archive
        .by_name(&name)
        .expect("a test makes sure that the license is there")
        .read_to_string(&mut text)
        .expect("the license is text");
    text
}

/// Makes sure that the back end is in `parent`, and gives its folder.
///
/// Each version has its own folder, so files of two versions never mix.
pub(crate) fn unpack(parent: &Path) -> io::Result<PathBuf> {
    // Two threads must not write the same file at the same time. If a thread
    // panicked before, the files are not a problem, because we check them all.
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|error| error.into_inner());

    let folder = parent.join(version());
    let mut archive = ZipArchive::new(Cursor::new(ARCHIVE))?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        // This is `None` for a name such as "../file", which is not in `folder`.
        let Some(name) = entry.enclosed_name() else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        if entry.is_dir() {
            continue;
        }
        let mut content = Vec::new();
        entry.read_to_end(&mut content)?;
        write_if_different(&folder.join(name), &content)?;
    }
    remove_other_versions(parent);
    Ok(folder)
}

/// Repairs a file that is missing, not complete, or changed.
fn write_if_different(path: &Path, content: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == content) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // Write a second file and rename it. A different Retract that starts now
    // then sees the old or the new file, but never a part of one.
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{}", std::process::id()));
    fs::write(&temporary, content)?;
    fs::rename(&temporary, path)
}

/// Deletes the back ends of older Retract versions.
fn remove_other_versions(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name() != version() {
            // An old folder uses space, but it is not a reason to stop.
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder for one test.
    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("retract-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        path
    }

    #[test]
    fn repairs_missing_and_changed_files() {
        let parent = folder("bundle");
        let package = unpack(&parent).unwrap().join("fuck_data_brokers");
        let original = fs::read(package.join("cli.py")).unwrap();

        fs::write(package.join("cli.py"), "changed").unwrap();
        fs::remove_file(package.join("tracker.py")).unwrap();
        fs::remove_dir_all(package.join("data")).unwrap();
        unpack(&parent).unwrap();

        assert!(fs::read(package.join("cli.py")).unwrap() == original);
        assert!(package.join("tracker.py").exists());
        assert!(package.join("data/brokers.json").exists());
        fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn removes_an_older_version() {
        let parent = folder("older");
        let old = parent.join("0.9");
        fs::create_dir_all(&old).unwrap();
        unpack(&parent).unwrap();
        assert!(!old.exists());
        fs::remove_dir_all(parent).unwrap();
    }

    /// The files `VERSION` and `backend.whl` must be for the same version. The
    /// license must be there too, because we give the back end to other people.
    #[test]
    fn has_the_correct_version_and_the_license() {
        assert!(license().starts_with("MIT License"));
    }
}
