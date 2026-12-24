//! Tests with the real Python tool. They need the back end, so a plain
//! `cargo test` does not run them. Use `cargo test -- --include-ignored`.

use std::env;
use std::fs;

use retract_core::places::PLACES;
use retract_core::{Backend, Details, Error, Mode};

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

/// Starts the back end with an empty folder and removes the folder after
/// the test.
fn with_backend(name: &str, test: impl FnOnce(&mut Backend)) {
    let data_dir = env::temp_dir().join(format!("retract-{name}-{}", std::process::id()));
    let mode = Mode::Test {
        data_dir: data_dir.clone(),
    };
    test(&mut Backend::start(mode).unwrap());
    fs::remove_dir_all(data_dir).unwrap();
}

#[test]
#[ignore = "needs the back end: run scripts/get-backend.sh first"]
fn saves_the_details_and_reads_them_again() {
    with_backend("details", |backend| {
        assert_eq!(backend.details().unwrap(), None);

        let details = Details {
            name: "Zoë Tester".into(),
            email: "new@example.com".into(),
            place: "texas".into(),
            email2: "old@example.com".into(),
            reply_only: true,
            ..Details::default()
        };
        backend.save_details(&details).unwrap();
        assert_eq!(backend.details().unwrap(), Some(details));
        assert_eq!(backend.status().unwrap().name, "Zoë Tester");
    });
}

#[test]
#[ignore = "needs the back end: run scripts/get-backend.sh first"]
fn the_list_of_places_is_the_same_as_in_the_tool() {
    with_backend("places", |backend| {
        let details = Details {
            name: "Test".into(),
            email: "test@example.com".into(),
            place: "nowhere".into(),
            ..Details::default()
        };
        // The tool refuses the unknown place and lists the ones it knows.
        let Err(Error::Refused(reason)) = backend.save_details(&details) else {
            panic!("the tool accepted an unknown place");
        };
        let (_, known) = reason.split_once(": ").unwrap();
        let known: Vec<&str> = known.split(", ").collect();
        let ours: Vec<&str> = PLACES.iter().map(|(code, _)| *code).collect();
        assert_eq!(ours, known);
    });
}

#[test]
#[ignore = "needs the back end: run scripts/get-backend.sh first"]
fn downloads_and_searches_the_broker_list() {
    with_backend("brokers", |backend| {
        assert_eq!(backend.find_brokers("").unwrap().matching, 0);

        // Without a network, the tool uses the list that it contains.
        backend.download_brokers().unwrap();
        let all = backend.find_brokers("").unwrap();
        assert!(all.matching > 500);
        assert_eq!(all.brokers.len(), 50);

        let some = backend.find_brokers("acxiom").unwrap();
        assert!(some.matching >= 1 && some.matching < all.matching);
        assert!(
            backend
                .find_brokers("no such broker")
                .unwrap()
                .brokers
                .is_empty()
        );
    });
}

#[test]
#[ignore = "needs the back end: run scripts/get-backend.sh first"]
fn writes_letters_and_marks_one_as_sent() {
    with_backend("letters", |backend| {
        let details = Details {
            name: "Zoë Tester".into(),
            email: "me@example.com".into(),
            place: "texas".into(),
            ..Details::default()
        };
        backend.save_details(&details).unwrap();
        backend.download_brokers().unwrap();
        assert_eq!(backend.unsent_letters().unwrap(), []);

        assert_eq!(backend.write_letters(3).unwrap(), 3);
        let letters = backend.unsent_letters().unwrap();
        assert_eq!(letters.len(), 3);
        for letter in &letters {
            assert!(letter.body.contains("Zoë Tester"));
            // In test mode, the mail must never have the address of a broker.
            let link = backend.mail_link(letter).unwrap();
            assert!(link.starts_with("mailto:me@example.com?subject="));
            assert!(!link.contains(&letter.to));
        }

        backend.mark_sent(&letters[0].reference).unwrap();
        assert_eq!(backend.unsent_letters().unwrap(), letters[1..]);
        assert_eq!(backend.status().unwrap().requests, 3);
        // The next letters go to different brokers.
        assert_eq!(backend.write_letters(2).unwrap(), 2);
        assert_eq!(backend.unsent_letters().unwrap().len(), 4);
    });
}
