//! The parts of `state.json` that we read.
//!
//! The tool keeps all its records in this file. Some of them, such as the text
//! of a letter, are not in any answer, so we read the file. We never write it.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::details::Details;
use crate::letters::Letter;

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct StateFile {
    pub profile: Option<Details>,
    /// The key is the reference of the request.
    requests: BTreeMap<String, Request>,
    /// The key is the code of the broker, for example "ca-1000".
    brokers: BTreeMap<String, BrokerRecord>,
    /// True when the user does not want to write to large platforms.
    avoid_apps: bool,
}

#[derive(Deserialize)]
struct Request {
    broker: String,
    state: String,
    subject: String,
    body: String,
    /// "form" when the broker takes requests only on its website.
    #[serde(default)]
    via: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct BrokerRecord {
    name: String,
    email: String,
    left_out: bool,
}

impl StateFile {
    /// The first letters that are written but not sent, in order of the
    /// broker name. These are the same rules as `unsent` in the Python tool.
    pub fn unsent_letters(self) -> Vec<Letter> {
        let mut letters: Vec<Letter> = self
            .requests
            .into_iter()
            .filter(|(_, request)| request.state == "draft" && request.via != "form")
            .filter(|(_, request)| !(self.avoid_apps && request.broker.starts_with("app-")))
            .filter_map(|(reference, request)| {
                // `?` leaves this closure with `None` if the broker is gone.
                let broker = self.brokers.get(&request.broker)?;
                if broker.email.is_empty() || broker.left_out {
                    return None;
                }
                Some(Letter {
                    reference,
                    broker: broker.name.clone(),
                    to: broker.email.clone(),
                    subject: request.subject,
                    body: request.body,
                })
            })
            .collect();
        letters.sort_by_key(|letter| letter.broker.to_lowercase());
        letters
    }
}

#[cfg(test)]
mod tests {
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
}
