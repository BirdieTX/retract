//! Tests with the real Python tool. They need the back end, so a plain
//! `cargo test` does not run them. Use `cargo test -- --include-ignored`.

use std::env;
use std::fs;

use retract_core::{Backend, Mode};

#[test]
#[ignore = "needs the back end: run scripts/get-backend.sh first"]
fn a_new_folder_is_empty_and_not_set_up() {
    let data_dir = env::temp_dir().join(format!("retract-status-{}", std::process::id()));
    let mode = Mode::Test {
        data_dir: data_dir.clone(),
    };

    let mut backend = Backend::start(mode).unwrap();
    let status = backend.status().unwrap();
    assert!(!status.is_set_up());
    assert_eq!(status.requests, 0);
    // The same process answers more than one request.
    assert_eq!(backend.status().unwrap(), status);

    drop(backend);
    assert!(data_dir.join("state.json").exists());
    fs::remove_dir_all(data_dir).unwrap();
}
