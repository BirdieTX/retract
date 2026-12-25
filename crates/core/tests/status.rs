//! Tests with the Python tool that is inside Retract. They need Python 3.

use std::env;
use std::fs;

use retract_core::places::PLACES;
use retract_core::{Backend, Details, Error, Standing};

#[test]
fn a_new_folder_is_empty_and_not_set_up() {
    let data_dir = env::temp_dir().join(format!("retract-status-{}", std::process::id()));

    let mut backend = Backend::start(data_dir.clone()).unwrap();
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
    test(&mut Backend::start(data_dir.clone()).unwrap());
    fs::remove_dir_all(data_dir).unwrap();
}

#[test]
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
            let link = letter.mail_link();
            assert!(link.starts_with(&format!("mailto:{}?subject=", letter.to)));
        }

        backend.mark_sent(&letters[0]).unwrap();
        assert_eq!(backend.unsent_letters().unwrap(), letters[1..]);
        assert_eq!(backend.status().unwrap().requests, 3);
        // The next letters go to different brokers.
        assert_eq!(backend.write_letters(2).unwrap(), 2);
        assert_eq!(backend.unsent_letters().unwrap().len(), 4);
    });
}

/// Sets up a user with `count` letters.
fn write_some(backend: &mut Backend, count: u32) {
    let details = Details {
        name: "Zoë Tester".into(),
        email: "me@example.com".into(),
        place: "texas".into(),
        ..Details::default()
    };
    backend.save_details(&details).unwrap();
    backend.download_brokers().unwrap();
    backend.write_letters(count).unwrap();
}

#[test]
fn undo_puts_the_file_back_exactly() {
    let data_dir = env::temp_dir().join(format!("retract-undo-{}", std::process::id()));
    let mut backend = Backend::start(data_dir.clone()).unwrap();
    write_some(&mut backend, 3);
    let file = data_dir.join("state.json");
    let before = fs::read(&file).unwrap();

    let letter = backend.unsent_letters().unwrap().remove(1);
    backend.mark_sent(&letter).unwrap();
    assert_ne!(fs::read(&file).unwrap(), before);
    backend.undo_sent(&letter.reference).unwrap();

    // Compare all bytes. This shows that Rust and Python write the file in the
    // same way and that nothing else changed. `assert!` does not print them.
    assert!(fs::read(&file).unwrap() == before);
    // Python can still read the file and use it.
    assert_eq!(backend.status().unwrap().requests, 3);
    assert!(backend.sent_requests().unwrap().is_empty());
    backend.mark_sent(&letter).unwrap();

    drop(backend);
    fs::remove_dir_all(data_dir).unwrap();
}

#[test]
fn removes_restores_and_deletes_a_request() {
    with_backend("remove", |backend| {
        write_some(backend, 2);
        let letter = backend.unsent_letters().unwrap().remove(0);
        backend.mark_sent(&letter).unwrap();
        let sent = backend.sent_requests().unwrap();
        let has_letter = |backend: &Backend| {
            let letters = backend.unsent_letters().unwrap();
            letters.iter().any(|l| l.broker == letter.broker)
        };

        // The tool must not write to a broker that the user removed.
        backend.remove_request(&letter.reference).unwrap();
        assert!(backend.sent_requests().unwrap().is_empty());
        backend.write_letters(1).unwrap();
        assert!(!has_letter(backend));

        // The tool saved the file, and the removed request is still there.
        assert_eq!(backend.removed_requests().unwrap(), sent);
        backend.restore_request(&letter.reference).unwrap();
        assert!(backend.removed_requests().unwrap().is_empty());
        assert_eq!(backend.sent_requests().unwrap(), sent);

        // A late reply works after a restore.
        let text = "We have deleted all of your personal information.";
        let reply = backend.read_reply(&letter.reference, text).unwrap();
        assert_eq!(reply.kind, "done");

        // After a permanent delete, the broker is new again.
        backend.remove_request(&letter.reference).unwrap();
        backend.delete_removed(&letter.reference).unwrap();
        assert!(backend.restore_request(&letter.reference).is_err());
        backend.write_letters(1).unwrap();
        assert!(has_letter(backend));
    });
}

#[test]
fn reads_replies() {
    with_backend("replies", |backend| {
        write_some(backend, 3);
        let letters = backend.unsent_letters().unwrap();
        for letter in &letters {
            backend.mark_sent(letter).unwrap();
        }
        let request = |backend: &Backend, reference: &str| {
            let all = backend.sent_requests().unwrap();
            all.into_iter().find(|r| r.reference == reference).unwrap()
        };

        let reference = &letters[0].reference;
        let text = "We have deleted all of your personal information.";
        let reply = backend.read_reply(reference, text).unwrap();
        assert_eq!(reply.kind, "done");
        assert!(!reply.has_answer());
        assert_eq!(request(backend, reference).state, "done");
        assert!(backend.undo_sent(reference).is_err());

        let reference = &letters[1].reference;
        let text = "Please send a copy of your passport to verify your identity.";
        let reply = backend.read_reply(reference, text).unwrap();
        assert!(reply.has_answer());
        // The answer is a letter that waits, and we can mark it as sent.
        let waiting = backend.unsent_letters().unwrap();
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].kind(), "Answer");
        let text = |backend: &Backend| request(backend, reference).state_text().to_string();
        assert_eq!(text(backend), "Your answer is not sent yet");
        backend.mark_sent(&waiting[0]).unwrap();
        assert_eq!(text(backend), "You answered their reply");
        assert!(backend.unsent_letters().unwrap().is_empty());

        // Nobody is late on the first day.
        let check = backend.check_late().unwrap();
        assert_eq!(check.text(), "No new reminders");
        assert!(check.complaints.is_empty());
    });
}

#[test]
fn writes_to_a_selected_broker_and_skips_one() {
    with_backend("choose", |backend| {
        write_some(backend, 1);
        // The full name finds one broker, or some brokers with longer names.
        let broker = |backend: &mut Backend, name: &str| {
            let found = backend.find_brokers(name).unwrap().brokers;
            found.into_iter().find(|b| b.name == name).expect(name)
        };
        let all = backend.find_brokers("").unwrap().brokers;
        let first = backend.unsent_letters().unwrap().remove(0).broker;
        assert_eq!(broker(backend, &first).standing(), Standing::Written);

        // Write to a broker that is not the next one on the list.
        let new: Vec<String> = all
            .iter()
            .filter(|b| b.standing() == Standing::New)
            .map(|b| b.name.clone())
            .collect();
        let selected = &new[10];
        backend.write_letter(selected).unwrap();
        let letters = backend.unsent_letters().unwrap();
        assert_eq!(letters.len(), 2);
        let letter = letters.iter().find(|l| l.broker == *selected).unwrap();
        assert!(backend.write_letter(selected).is_err());
        assert!(backend.write_letter("no such broker").is_err());

        // A skip deletes the letter, and the tool does not write a new one.
        backend.skip_broker(&first).unwrap();
        assert_eq!(broker(backend, &first).standing(), Standing::Skipped);
        assert_eq!(backend.unsent_letters().unwrap().len(), 1);
        backend.write_letters(3).unwrap();
        let letters = backend.unsent_letters().unwrap();
        assert!(letters.iter().all(|l| l.broker != first));
        backend.stop_skipping(&first).unwrap();
        assert_eq!(broker(backend, &first).standing(), Standing::New);

        // After a send, and after the user removes the request.
        backend.mark_sent(letter).unwrap();
        assert_eq!(broker(backend, selected).standing(), Standing::Asked);
        backend.remove_request(&letter.reference).unwrap();
        assert_eq!(broker(backend, selected).standing(), Standing::Removed);

        // These groups get a letter only if the user selects a broker.
        for name in ["Booking.com", "Datagma"] {
            assert_eq!(broker(backend, name).standing(), Standing::OnlyIfSelected);
            backend.write_letter(name).unwrap();
            assert_eq!(broker(backend, name).standing(), Standing::Written);
        }
        // The tool agrees that this broker is not for people in Texas.
        let name = "Data HQ Limited";
        assert_eq!(broker(backend, name).standing(), Standing::Elsewhere);
        assert!(backend.write_letter(name).is_err());
        assert_eq!(broker(backend, "AT&T").standing(), Standing::Other);
    });
}

#[test]
fn website_forms() {
    with_backend("forms", |backend| {
        assert!(backend.forms().unwrap().is_empty());
        write_some(backend, 1);
        // To read the list must not write new texts.
        assert!(backend.forms().unwrap().is_empty());
        let count = backend.find_forms().unwrap();
        let forms = backend.forms().unwrap();
        assert!(count > 10);
        assert_eq!(forms.len(), count);
        assert_eq!(backend.find_forms().unwrap(), 0);
        assert_eq!(backend.unsent_letters().unwrap().len(), 1);
        for form in &forms {
            assert!(form.text.contains(&form.reference), "{}", form.broker);
        }
        let details = &forms[0].details;
        assert!(details.contains(&("Full legal name", "Zoë Tester".into())));

        let standing = |backend: &mut Backend, name: &str| {
            let found = backend.find_brokers(name).unwrap().brokers;
            let broker = found.into_iter().find(|b| b.name == name);
            broker.expect(name).standing()
        };
        let first = &forms[0];
        assert_eq!(standing(backend, &first.broker), Standing::FormWritten);

        // The user submits it, and then says that this is not true.
        backend.mark_submitted(&first.reference).unwrap();
        let request = backend.sent_requests().unwrap().remove(0);
        assert!(request.is_form && request.can_undo);
        assert_eq!(backend.forms().unwrap().len(), count - 1);
        backend.undo_sent(&first.reference).unwrap();
        assert_eq!(backend.forms().unwrap(), forms);

        // The form wants an identity document, and there is no email address.
        let reply = backend.refuse_id(&first.reference).unwrap();
        assert!(!reply.text().is_empty());
        assert_eq!(backend.sent_requests().unwrap()[0].state, "id_wall");

        // A skip takes the form away. The user can also select one broker.
        let second = &forms[1].broker;
        backend.skip_broker(second).unwrap();
        assert!(backend.forms().unwrap().iter().all(|f| f.broker != *second));
        assert_eq!(backend.find_forms().unwrap(), 0);
        backend.stop_skipping(second).unwrap();
        assert_eq!(standing(backend, second), Standing::OnlyForm);
        backend.write_form(second).unwrap();
        assert!(backend.forms().unwrap().iter().any(|f| f.broker == *second));

        // A broker that got an email can also answer that it wants a form.
        let letter = backend.unsent_letters().unwrap().remove(0);
        backend.mark_sent(&letter).unwrap();
        let text = "To submit a request, please use our online privacy request form.";
        let reply = backend.read_reply(&letter.reference, text).unwrap();
        assert_eq!(reply.kind, "use_form");
        assert!(!reply.text().contains("run \""), "{}", reply.text());
        let forms = backend.forms().unwrap();
        assert!(forms.iter().any(|f| f.reference == letter.reference));
    });
}
