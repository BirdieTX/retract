//! The parts of `state.json` that we read, and the changes that we make.
//!
//! The tool keeps all its records in this file. Some of them, such as the text
//! of a letter, are not in any answer, so we read the file.
//!
//! The tool cannot undo a "sent" record or remove a request, so Retract does
//! that itself. The `file` module writes the file safely.
//!
//! A removed request is not deleted. It moves to our own part of the file,
//! [`REMOVED`]. The tool ignores that part, but keeps it when it saves.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::details::Details;
use crate::error::{Error, Result};
use crate::letters::Letter;
use crate::requests::Request;

/// The name of our own part of the file.
const REMOVED: &str = "retract_removed";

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
    /// The requests that the user removed. The key is the reference.
    #[serde(rename = "retract_removed")]
    removed: BTreeMap<String, RemovedRecord>,
}

#[derive(Deserialize)]
struct RemovedRecord {
    request: RequestRecord,
    broker: BrokerRecord,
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
    /// The mail server accepted these mails. Empty if the user sent the letter.
    sent_ids: Vec<String>,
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
    /// The codes of the places that the broker has data about. `None` means all.
    only: Option<Vec<String>>,
}

impl BrokerRecord {
    /// The same rule as `covers` in the Python tool.
    fn covers(&self, place: &str) -> bool {
        let Some(only) = &self.only else {
            return true;
        };
        let has = |code: &str| only.iter().any(|only| only == code);
        // The tool has more than one law for these two countries of the EU.
        has(place) || (matches!(place, "spain" | "austria") && has("eu"))
    }
}

impl RequestRecord {
    /// True when this record is only a letter or a form that nobody sent.
    fn is_new_letter(&self) -> bool {
        self.state == "draft" && self.sent_at == 0
    }

    /// An undo is safe only when nothing happened after "sent". If the broker
    /// answered, then the letter was sent.
    fn can_undo(&self) -> bool {
        self.state == "sent"
            // Retract sent it itself, so we know that it went out.
            && self.sent_ids.is_empty()
            && self.answers.is_empty()
            && self.reminded.is_none()
            && !self.log.iter().any(|line| line.contains("  Reply: "))
    }

    fn to_request(&self, reference: &str, broker: Option<&BrokerRecord>) -> Request {
        Request {
            reference: reference.to_string(),
            // If the broker is not on the list now, show its code.
            broker: broker.map_or(&self.broker, |b| &b.name).clone(),
            state: self.state.clone(),
            sent_at: self.sent_at,
            due_at: self.due_at,
            their_reference: self.their_ref.clone(),
            subject: self.subject.clone(),
            body: self.body.clone(),
            history: self.log.clone(),
            answer_waits: false,
            can_undo: self.can_undo(),
            is_form: self.via == "form",
        }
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
        let requests = self
            .requests
            .iter()
            .filter(|(_, record)| !record.is_new_letter())
            .map(|(reference, record)| {
                let mut request = record.to_request(reference, self.brokers.get(&record.broker));
                request.answer_waits = self
                    .mail
                    .iter()
                    .any(|mail| mail.reference == *reference && mail.label.starts_with("answer-"));
                request
            });
        newest_first(requests)
    }

    /// The names of the brokers that have no data about people from the place
    /// of the user.
    pub fn brokers_elsewhere(&self) -> BTreeSet<&str> {
        let Some(details) = &self.profile else {
            return BTreeSet::new();
        };
        let brokers = self.brokers.values();
        brokers
            .filter(|broker| !broker.covers(&details.place))
            .map(|broker| broker.name.as_str())
            .collect()
    }

    /// The requests that the user removed, with the newest first.
    pub fn removed_requests(&self) -> Vec<Request> {
        newest_first(
            self.removed
                .iter()
                .map(|(reference, old)| old.request.to_request(reference, Some(&old.broker))),
        )
    }
}

fn newest_first(requests: impl Iterator<Item = Request>) -> Vec<Request> {
    let mut requests: Vec<Request> = requests.collect();
    // Compare the time first, then the name. `Reverse` puts the largest time
    // at the top.
    requests.sort_by_key(|r| (Reverse(r.sent_at), r.broker.to_lowercase()));
    requests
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
            "Retract cannot undo this. Retract sent the email itself, the broker answered, or \
             there is a later email."
                .into(),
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

/// Moves a request to the removed ones.
///
/// The tool does not see the request after this, so it thinks that the broker
/// never got a letter. We put the broker on the "skip" list of the tool.
/// Without that, the tool would write to it again.
pub(crate) fn remove_request(state: &mut Value, reference: &str) -> Result<()> {
    let request = object(state, "requests")?
        // `shift_remove` keeps the order of the other requests.
        .shift_remove(reference)
        .ok_or_else(|| no_request(reference))?;

    // The mail that waits for this request moves with it.
    let mut mail = Vec::new();
    if let Some(all) = state.get_mut("mail").and_then(Value::as_array_mut) {
        (mail, *all) = std::mem::take(all)
            .into_iter()
            .partition(|item| item["ref"] == reference);
    }

    let code = request["broker"].as_str().unwrap_or_default().to_string();
    // Keep a copy of the broker. It can leave the list before a restore.
    let broker = match state["brokers"].get(&code) {
        Some(broker) => broker.clone(),
        None => json!({ "name": code }),
    };
    // Some companies are on the list two times. Skip the other one too.
    let mut skip = vec![code];
    skip.extend(broker["same_as"].as_str().map(str::to_string));

    let mut skipped = skip_list(state);
    // Remember only the codes that we add. The user can have others there.
    skip.retain(|code| skipped.insert(code.clone()));
    set_skip_list(state, skipped);

    object(state, REMOVED)?.insert(
        reference.to_string(),
        json!({ "request": request, "mail": mail, "broker": broker, "skip": skip }),
    );
    Ok(())
}

/// Puts a removed request back, with its mail.
pub(crate) fn restore_request(state: &mut Value, reference: &str) -> Result<()> {
    let old = take_removed(state, reference)?;
    let code = old["request"]["broker"].as_str().unwrap_or_default();

    // The tool cannot work with a request that has no broker. If the broker
    // left the list, put it back in the way that the tool does this:
    // "left_out" means that it gets no more mail.
    let brokers = object(state, "brokers")?;
    if !brokers.contains_key(code) {
        let mut broker = old["broker"].clone();
        broker["left_out"] = true.into();
        brokers.insert(code.to_string(), broker);
    }

    if let Some(mail) = old["mail"].as_array().filter(|mail| !mail.is_empty()) {
        let all = state["mail"].as_array().cloned().unwrap_or_default();
        state["mail"] = all.into_iter().chain(mail.iter().cloned()).collect();
    }
    object(state, "requests")?.insert(reference.to_string(), old["request"].clone());
    Ok(())
}

/// Deletes a removed request. The broker can get a new letter after this.
pub(crate) fn delete_removed(state: &mut Value, reference: &str) -> Result<()> {
    take_removed(state, reference)?;
    Ok(())
}

/// Takes a request out of the removed ones and ends the "skip" for its broker.
fn take_removed(state: &mut Value, reference: &str) -> Result<Value> {
    let removed = object(state, REMOVED)?;
    let old = removed
        .shift_remove(reference)
        .ok_or_else(|| no_request(reference))?;

    let mut skipped = skip_list(state);
    for code in old["skip"].as_array().into_iter().flatten() {
        // A different removed request can be for the same broker. Then that
        // one takes the "skip", and the broker stays on the list.
        let other = object(state, REMOVED)?.values_mut().find(|other| {
            other["request"]["broker"] == *code || other["broker"]["same_as"] == *code
        });
        match (other.and_then(|o| o["skip"].as_array_mut()), code.as_str()) {
            (Some(skip), _) => skip.push(code.clone()),
            (None, Some(code)) => {
                skipped.remove(code);
            }
            (None, None) => {}
        }
    }
    set_skip_list(state, skipped);

    // Do not leave an empty part in the file.
    if object(state, REMOVED)?.is_empty() {
        object_of(state)?.shift_remove(REMOVED);
    }
    Ok(old)
}

/// Puts a broker on the "skip" list and deletes its letter that is not sent.
/// These are the same rules as `skip_brokers` in the Python tool, but for the
/// full name of one broker.
pub(crate) fn skip_broker(state: &mut Value, name: &str) -> Result<()> {
    let code = broker_code(state, name)?;
    object(state, "requests")?.retain(|_, request| {
        let is_new_letter = request["state"] == "draft" && request["sent_at"] == 0;
        !(request["broker"] == *code && is_new_letter)
    });
    let mut skipped = skip_list(state);
    skipped.insert(code);
    set_skip_list(state, skipped);
    Ok(())
}

pub(crate) fn stop_skipping(state: &mut Value, name: &str) -> Result<()> {
    let code = broker_code(state, name)?;
    // While a request is removed, Retract must not write to its broker.
    let mut removed = object(state, REMOVED)?.values();
    if removed.any(|old| old["request"]["broker"] == *code) {
        return Err(Error::Refused(
            "You removed the request to this broker. Restore it on the Sent page first.".into(),
        ));
    }
    if object(state, REMOVED)?.is_empty() {
        object_of(state)?.shift_remove(REMOVED);
    }
    let mut skipped = skip_list(state);
    skipped.remove(&code);
    set_skip_list(state, skipped);
    Ok(())
}

/// Finds the code of a broker. If two brokers have the same name, we do not know
/// which one the user means.
fn broker_code(state: &Value, name: &str) -> Result<String> {
    let brokers = state["brokers"].as_object().into_iter().flatten();
    let codes: Vec<&String> = brokers
        .filter(|(_, broker)| broker["name"] == *name)
        .map(|(code, _)| code)
        .collect();
    match codes.as_slice() {
        [code] => Ok(code.to_string()),
        _ => Err(Error::Refused(format!(
            "Cannot find one broker with the name {name}."
        ))),
    }
}

/// The codes of the brokers that the tool must not write to. A `BTreeSet` is
/// always in order, and the tool also keeps this list in order.
fn skip_list(state: &Value) -> BTreeSet<String> {
    let codes = state["skip"].as_array().into_iter().flatten();
    codes.filter_map(|c| c.as_str().map(String::from)).collect()
}

fn set_skip_list(state: &mut Value, skipped: BTreeSet<String>) {
    if !skipped.is_empty() {
        state["skip"] = skipped.into_iter().collect();
    } else if let Some(all) = state.as_object_mut() {
        all.shift_remove("skip");
    }
}

fn object_of(value: &mut Value) -> Result<&mut Map<String, Value>> {
    value
        .as_object_mut()
        .ok_or_else(|| Error::Refused("The records have an unknown format.".into()))
}

/// One part of the file. If it is not there, this makes an empty one.
fn object<'a>(state: &'a mut Value, name: &str) -> Result<&'a mut Map<String, Value>> {
    let part = object_of(state)?.entry(name).or_insert_with(|| json!({}));
    object_of(part)
}

fn no_request(reference: &str) -> Error {
    Error::Refused(format!("There is no request {reference}."))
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

    /// The files must have the same data. The order can be different.
    #[test]
    fn restore_puts_everything_back() {
        let mut state = sample();
        remove_request(&mut state, "req-1").unwrap();
        assert_eq!(state["skip"], json!(["a"]));
        let file: StateFile = serde_json::from_value(state.clone()).unwrap();
        assert_eq!(file.sent_requests().len(), 1);
        assert_eq!(file.removed_requests()[0].broker, "Alpha");
        // The reminder for this request must not wait for the user now.
        assert_eq!(file.unsent_letters().len(), 1);

        restore_request(&mut state, "req-1").unwrap();
        state["mail"].as_array_mut().unwrap().reverse();
        assert_eq!(state, sample());
    }

    #[test]
    fn a_broker_stays_skipped_until_its_last_removed_request() {
        let mut state = sample();
        remove_request(&mut state, "req-1").unwrap();
        remove_request(&mut state, "req-2").unwrap();
        delete_removed(&mut state, "req-1").unwrap();
        assert_eq!(state["skip"], json!(["a"]));
        delete_removed(&mut state, "req-2").unwrap();
        assert!(state.get("skip").is_none());
        assert!(state.get(REMOVED).is_none());
    }

    #[test]
    fn skips_one_broker_and_ends_the_skip() {
        let mut state = sample();
        state["brokers"]["b"] = json!({ "name": "Alpha Data", "email": "b@example.com" });
        state["requests"]["req-3"] = json!({ "broker": "b", "state": "draft", "sent_at": 0 });
        let before = state.clone();

        // "Alpha" is also a part of the other name, but only one is skipped.
        skip_broker(&mut state, "Alpha").unwrap();
        assert_eq!(state["skip"], json!(["a"]));
        // A request that was sent stays, and so does the letter of the other broker.
        assert_eq!(state["requests"], before["requests"]);
        stop_skipping(&mut state, "Alpha").unwrap();
        assert_eq!(state, before);

        skip_broker(&mut state, "Alpha Data").unwrap();
        assert!(state["requests"].get("req-3").is_none());
        assert!(skip_broker(&mut state, "Alp").is_err());
    }

    #[test]
    fn a_removed_request_keeps_the_skip() {
        let mut state = sample();
        remove_request(&mut state, "req-1").unwrap();
        let before = state.clone();
        assert!(stop_skipping(&mut state, "Alpha").is_err());
        assert_eq!(state, before);
    }

    #[test]
    fn keeps_a_skip_that_the_user_made() {
        let mut state = sample();
        state["skip"] = json!(["a", "b"]);
        remove_request(&mut state, "req-1").unwrap();
        restore_request(&mut state, "req-1").unwrap();
        assert_eq!(state["skip"], json!(["a", "b"]));
    }

    #[test]
    fn restores_a_broker_that_left_the_list() {
        let mut state = sample();
        remove_request(&mut state, "req-1").unwrap();
        state["brokers"] = json!({});
        restore_request(&mut state, "req-1").unwrap();
        assert_eq!(state["brokers"]["a"]["name"], "Alpha");
        assert_eq!(state["brokers"]["a"]["left_out"], true);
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
