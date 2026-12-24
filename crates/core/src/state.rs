//! The parts of `state.json` that we read, and the two changes that we make.
//!
//! The tool keeps all its records in this file. Some of them, such as the text
//! of a letter, are not in any answer, so we read the file.
//!
//! The tool cannot undo a "sent" record, so Retract does that itself. The
//! `file` module contains the code that writes the file safely.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::details::Details;
use crate::error::{Error, Result};
use crate::letters::Letter;
use crate::requests::Request;

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct StateFile {
    pub profile: Option<Details>,
    /// The key is the reference of the request.
    requests: BTreeMap<String, RequestRecord>,
    /// The key is the code of the broker, for example "ca-1000".
    brokers: BTreeMap<String, BrokerRecord>,
    /// Later mail for a request: answers, reminders and final notices.
    mail: Vec<MailRecord>,
    /// True when the user does not want to write to large platforms.
    avoid_apps: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RequestRecord {
    broker: String,
    state: String,
    subject: String,
    body: String,
    /// "form" when the broker takes requests only on its website.
    via: String,
    sent_at: i64,
    due_at: i64,
    their_ref: String,
    /// The kinds of answers that the user gave to the broker.
    answers: Vec<String>,
    /// The time of the reminder, if there is one.
    reminded: Option<i64>,
    log: Vec<String>,
}

#[derive(Deserialize)]
struct MailRecord {
    #[serde(rename = "ref")]
    reference: String,
    label: String,
    subject: String,
    body: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct BrokerRecord {
    name: String,
    email: String,
    left_out: bool,
}

impl RequestRecord {
    /// True when this record is only a letter that nobody sent.
    fn is_new_letter(&self) -> bool {
        self.state == "draft" && self.sent_at == 0
    }

    /// An undo is safe only when nothing happened after "sent". If the broker
    /// answered, then the letter was sent.
    fn can_undo(&self) -> bool {
        self.state == "sent"
            && self.via != "form"
            && self.answers.is_empty()
            && self.reminded.is_none()
            && !self.log.iter().any(|line| line.contains("  Reply: "))
    }
}

impl StateFile {
    /// All mail that is written but not sent, in order of the broker name.
    /// These are the same rules as `unsent` in the Python tool.
    pub fn unsent_letters(&self) -> Vec<Letter> {
        let first = self
            .requests
            .iter()
            .filter(|(_, request)| request.state == "draft" && request.via != "form")
            .filter(|(_, request)| {
                let blocked = self.avoid_apps && request.broker.starts_with("app-");
                !blocked || request.sent_at != 0
            })
            .filter_map(|(reference, request)| {
                self.letter(reference, None, &request.subject, &request.body)
            });
        let later = self.mail.iter().filter_map(|mail| {
            self.letter(
                &mail.reference,
                Some(&mail.label),
                &mail.subject,
                &mail.body,
            )
        });

        let mut letters: Vec<Letter> = first.chain(later).collect();
        letters.sort_by_key(|letter| letter.broker.to_lowercase());
        letters
    }

    /// Makes a letter, or gives `None` if there is nobody to send it to.
    fn letter(
        &self,
        reference: &str,
        label: Option<&str>,
        subject: &str,
        body: &str,
    ) -> Option<Letter> {
        // `?` leaves the function with `None` if the record is gone.
        let request = self.requests.get(reference)?;
        let broker = self.brokers.get(&request.broker)?;
        if broker.email.is_empty() || broker.left_out {
            return None;
        }
        Some(Letter {
            reference: reference.to_string(),
            label: label.map(str::to_string),
            broker: broker.name.clone(),
            to: broker.email.clone(),
            subject: subject.to_string(),
            body: body.to_string(),
        })
    }

    /// The requests that were sent, with the newest first.
    pub fn sent_requests(&self) -> Vec<Request> {
        let mut requests: Vec<Request> =
            self.requests
                .iter()
                .filter(|(_, record)| !record.is_new_letter())
                .map(|(reference, record)| Request {
                    reference: reference.clone(),
                    broker: match self.brokers.get(&record.broker) {
                        Some(broker) => broker.name.clone(),
                        None => record.broker.clone(),
                    },
                    state: record.state.clone(),
                    sent_at: record.sent_at,
                    due_at: record.due_at,
                    their_reference: record.their_ref.clone(),
                    subject: record.subject.clone(),
                    body: record.body.clone(),
                    history: record.log.clone(),
                    answer_waits: self.mail.iter().any(|mail| {
                        mail.reference == *reference && mail.label.starts_with("answer-")
                    }),
                    can_undo: record.can_undo(),
                })
                .collect();
        // Compare the time first, then the name. `Reverse` puts the largest
        // time at the top.
        requests.sort_by_key(|r| (Reverse(r.sent_at), r.broker.to_lowercase()));
        requests
    }
}

/// Records that the user did not send this letter. It is a new letter again.
///
/// This changes the complete file as a [`Value`], not as a [`StateFile`]. A
/// `StateFile` has only the fields that we know, so all others would be lost.
pub(crate) fn undo_sent(state: &mut Value, reference: &str) -> Result<()> {
    let request = state["requests"]
        .get_mut(reference)
        .ok_or_else(|| no_request(reference))?;
    let record: RequestRecord = serde_json::from_value(request.clone())?;
    if !record.can_undo() {
        return Err(Error::Refused(
            "Retract cannot undo this. The broker answered, or there is a later mail.".into(),
        ));
    }
    request["state"] = "draft".into();
    request["sent_at"] = 0.into();
    request["due_at"] = 0.into();
    // The last line of the history says "Sent", and that is not true now.
    if let Some(log) = request["log"].as_array_mut() {
        log.pop();
    }
    Ok(())
}

/// Deletes the record of a request, with the mail that waits for it.
pub(crate) fn remove_request(state: &mut Value, reference: &str) -> Result<()> {
    state["requests"]
        .as_object_mut()
        // `shift_remove` keeps the order of the other requests.
        .and_then(|requests| requests.shift_remove(reference))
        .ok_or_else(|| no_request(reference))?;
    if let Some(mail) = state.get_mut("mail").and_then(Value::as_array_mut) {
        mail.retain(|item| item["ref"] != reference);
    }
    Ok(())
}

fn no_request(reference: &str) -> Error {
    Error::Refused(format!("There is no request {reference}."))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn finds_only_the_letters_that_can_be_sent() {
        let state: StateFile = serde_json::from_str(
            r#"{
                "profile": null,
                "brokers": {
                    "b": { "name": "beta", "email": "b@example.com" },
                    "a": { "name": "Alpha", "email": "a@example.com" },
                    "none": { "name": "No address" },
                    "out": { "name": "Out", "email": "o@example.com", "left_out": true }
                },
                "requests": {
                    "req-1": { "broker": "b", "state": "draft", "subject": "s", "body": "t" },
                    "req-2": { "broker": "a", "state": "draft", "subject": "s", "body": "t" },
                    "req-3": { "broker": "a", "state": "sent", "subject": "s", "body": "t" },
                    "req-4": { "broker": "a", "state": "draft", "subject": "s", "body": "t", "via": "form" },
                    "req-5": { "broker": "none", "state": "draft", "subject": "s", "body": "t" },
                    "req-6": { "broker": "out", "state": "draft", "subject": "s", "body": "t" }
                }
            }"#,
        )
        .unwrap();
        let letters = state.unsent_letters();
        let references: Vec<&str> = letters.iter().map(|l| l.reference.as_str()).collect();
        assert_eq!(references, ["req-2", "req-1"]);
    }
    fn sample() -> Value {
        json!({
            "brokers": { "a": { "name": "Alpha", "email": "a@example.com" } },
            "requests": {
                "req-1": { "broker": "a", "state": "sent", "subject": "s", "body": "t",
                           "sent_at": 10, "due_at": 20, "unknown field": [1.5],
                           "log": ["day  Letter written.", "day  Sent. They have until day."] },
                "req-2": { "broker": "a", "state": "acknowledged", "subject": "s", "body": "t",
                           "sent_at": 30, "due_at": 40, "log": ["day  Reply: received."] }
            },
            "mail": [
                { "ref": "req-1", "label": "reminder", "subject": "s", "body": "t" },
                { "ref": "req-2", "label": "answer-refused", "subject": "s", "body": "t" }
            ]
        })
    }

    #[test]
    fn undo_makes_a_new_letter_again() {
        let mut state = sample();
        undo_sent(&mut state, "req-1").unwrap();
        let request = &state["requests"]["req-1"];
        assert_eq!(request["state"], "draft");
        assert_eq!(request["sent_at"], 0);
        assert_eq!(request["log"], json!(["day  Letter written."]));
        assert_eq!(request["unknown field"], json!([1.5]));
    }

    #[test]
    fn undo_refuses_when_the_broker_answered() {
        let mut state = sample();
        assert!(matches!(
            undo_sent(&mut state, "req-2"),
            Err(Error::Refused(_))
        ));
        assert!(matches!(
            undo_sent(&mut state, "req-9"),
            Err(Error::Refused(_))
        ));
        assert_eq!(state, sample());
    }

    #[test]
    fn remove_deletes_the_request_and_its_mail_only() {
        let mut state = sample();
        remove_request(&mut state, "req-1").unwrap();
        let file: StateFile = serde_json::from_value(state).unwrap();
        assert_eq!(file.sent_requests().len(), 1);
        let mail = file.unsent_letters();
        assert_eq!(mail.len(), 1);
        assert_eq!(mail[0].mark(), "req-2:answer-refused");
    }

    #[test]
    fn the_newest_request_is_first() {
        let file: StateFile = serde_json::from_value(sample()).unwrap();
        let requests = file.sent_requests();
        assert_eq!(requests[0].reference, "req-2");
        assert!(!requests[0].can_undo);
        assert!(requests[1].can_undo);
        assert!(requests[1].is_late(21) && !requests[1].is_late(19));
    }
}
