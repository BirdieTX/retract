//! Changes the data from `retract-core` to JSON text.
//!
//! QML cannot read a Rust struct. It has `JSON.parse`, so one text for each list
//! is the simplest way to give it the data. The words that the user sees are
//! here or in the QML files, not in `retract-core`.

use retract_core::places::PLACES;
use retract_core::{
    Complaint, Details, Form, FoundReply, Letter, MailInfo, Provider, Request, SearchResult,
    SendInfo, notice,
};
use serde_json::{Value, json};

/// The message about the early test version, if the user must see it.
pub fn notice() -> Value {
    if notice::must_show() {
        json!({ "title": notice::TITLE, "text": notice::TEXT })
    } else {
        Value::Null
    }
}

pub fn places() -> Value {
    PLACES
        .iter()
        .map(|(code, name)| json!({ "code": code, "name": name }))
        .collect()
}

pub fn details(details: &Details) -> Value {
    json!({
        "name": details.name,
        "email": details.email,
        "place": details.place,
        "city": details.city,
        "region": details.region,
        "country": details.country,
    })
}

pub fn brokers(found: &SearchResult) -> Value {
    let rows: Value = found
        .brokers
        .iter()
        .map(|broker| {
            let standing = broker.standing();
            json!({
                "title": broker.name,
                "subtitle": broker.text(),
                "canWrite": standing.can_write(),
                "canWriteForm": standing.can_write_form(),
                "canSkip": standing.can_skip(),
                "canStopSkipping": standing.can_stop_skipping(),
            })
        })
        .collect();
    json!({ "count": count_text(found), "rows": rows })
}

fn count_text(found: &SearchResult) -> String {
    let shown = found.brokers.len();
    match found.matching {
        0 => "No broker has this text in its name.".to_string(),
        1 => "1 broker".to_string(),
        all if all > shown => {
            format!("The first {shown} of {all} brokers. Type a name to find others.")
        }
        all => format!("{all} brokers"),
    }
}

pub fn letters(letters: &[Letter]) -> Value {
    letters
        .iter()
        .map(|letter| {
            json!({
                "mark": letter.mark(),
                "title": letter.broker,
                "subtitle": format!("{} to {}", letter.kind(), letter.to),
            })
        })
        .collect()
}

/// One letter, for the dialog.
pub fn letter(letter: &Letter, info: &SendInfo) -> Value {
    json!({
        "mark": letter.mark(),
        "title": letter.broker,
        "header": info.header(letter),
        "body": letter.body,
        "note": info.note().unwrap_or_default(),
        "question": info.question(letter),
        "direct": info.direct,
        "link": letter.mail_link(),
    })
}

pub fn forms(forms: &[Form]) -> Value {
    forms
        .iter()
        .map(|form| {
            let details: Value = form
                .details
                .iter()
                .map(|(label, value)| json!({ "label": label, "value": value }))
                .collect();
            json!({
                "reference": form.reference,
                "title": form.broker,
                "website": form.website(),
                "url": form.url,
                "instructions": form.instructions,
                "details": details,
                "text": form.text,
            })
        })
        .collect()
}

/// `now` is in seconds since 1970.
pub fn requests(requests: &[Request], now: i64) -> Value {
    requests
        .iter()
        .map(|request| {
            let history: Value = request
                .history
                .iter()
                .map(|line| {
                    // Each line is a date, two spaces, and a text.
                    let (date, text) = line.split_once("  ").unwrap_or(("", line));
                    json!({ "date": date, "text": text })
                })
                .collect();
            json!({
                "reference": request.reference,
                "title": request.broker,
                "status": request.state_text(),
                "sentAt": request.sent_at,
                // 0 means that the broker has no deadline now.
                "dueAt": if request.is_waiting() { request.due_at } else { 0 },
                "late": request.is_late(now),
                "theirReference": request.their_reference,
                "subject": request.subject,
                "body": request.body,
                "history": history,
                "canUndo": request.can_undo,
                "isForm": request.is_form,
            })
        })
        .collect()
}

pub fn complaints(complaints: &[Complaint]) -> Value {
    complaints
        .iter()
        .map(|complaint| {
            json!({
                "title": complaint.broker,
                "subtitle": format!(
                    "The broker {}. You can report it to {}.\n{}",
                    complaint.why, complaint.regulator, complaint.how
                ),
            })
        })
        .collect()
}

pub fn replies(found: &[FoundReply]) -> Value {
    found
        .iter()
        .map(|item| {
            let mut text = item.reply.text();
            if item.reply.has_answer() {
                text.push_str("\nThere is an answer for you to send on the Emails page.");
            }
            json!({ "title": item.broker, "subtitle": text })
        })
        .collect()
}

pub fn mail(info: &MailInfo) -> Value {
    json!({
        "email": info.email,
        "connected": info.connected,
        "help": info.provider.help(),
        "canConnect": info.can_connect(),
        "possible": info.provider != Provider::Microsoft,
        "needsServers": info.provider == Provider::Unknown,
    })
}

#[cfg(test)]
mod tests {
    use retract_core::Broker;

    use super::*;

    #[test]
    fn says_when_the_list_is_not_complete() {
        let broker = Broker {
            name: "Dun & <Bradstreet>".into(),
            email: String::new(),
            website: String::new(),
            registered: true,
            status: String::new(),
            removed: false,
            elsewhere: false,
        };
        let found = SearchResult {
            matching: 812,
            brokers: vec![broker; 50],
        };
        let view = brokers(&found);
        assert!(
            view["count"]
                .as_str()
                .unwrap()
                .starts_with("The first 50 of 812")
        );
        assert_eq!(view["rows"][0]["title"], "Dun & <Bradstreet>");
        assert_eq!(
            view["rows"][0]["subtitle"],
            "On a government registry\nTakes requests only on its website"
        );
    }

    #[test]
    fn a_finished_request_has_no_deadline() {
        let mut request = Request {
            reference: "req-1".into(),
            broker: "Example".into(),
            state: "sent".into(),
            sent_at: 10,
            due_at: 20,
            their_reference: String::new(),
            subject: String::new(),
            body: String::new(),
            history: vec!["2026-12-24  Letter written.".into()],
            answer_waits: false,
            can_undo: true,
            is_form: false,
        };
        let view = requests(&[request.clone()], 30);
        assert_eq!(view[0]["dueAt"], 20);
        assert_eq!(view[0]["late"], true);
        assert_eq!(view[0]["history"][0]["text"], "Letter written.");

        request.state = "done".into();
        let view = requests(&[request], 30);
        assert_eq!(view[0]["dueAt"], 0);
        assert_eq!(view[0]["late"], false);
    }
}
