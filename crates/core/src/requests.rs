//! The requests that the user sent, and what the brokers said.

use serde::Deserialize;
use serde::de::IgnoredAny;

/// A request that is not only a new letter: it was sent at least one time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The name of the request, for example "req-1a2b3c4d".
    pub reference: String,
    /// The name of the broker.
    pub broker: String,
    /// The word that the tool uses, for example "sent". For the user, use
    /// [`Request::state_text`].
    pub state: String,
    /// Seconds since 1970, or 0 when there is no date.
    pub sent_at: i64,
    pub due_at: i64,
    /// The number that the broker gave to the request. It can be empty.
    pub their_reference: String,
    pub subject: String,
    pub body: String,
    /// One line for each event, with the oldest first.
    pub history: Vec<String>,
    /// True when an answer to the broker is written but not sent.
    pub answer_waits: bool,
    /// True when Retract can record that the letter was not sent.
    pub can_undo: bool,
    /// True when this is a website form and not an email.
    pub is_form: bool,
}

impl Request {
    pub fn state_text(&self) -> &str {
        match self.state.as_str() {
            "draft" => "Must be sent again",
            "sent" => "Sent, no answer yet",
            "acknowledged" => "The broker received it",
            "answered" if self.answer_waits => "Your answer is not sent yet",
            "answered" => "You answered their reply",
            "done" => "The broker says that it is deleted",
            "no_record" => "The broker has no data about you",
            "suppressed" => "You are opted out, deletion is not confirmed",
            "refused" => "The broker refused",
            "bounced" => "The email address does not work",
            "form" | "form_blocked" | "form_followup" => "The broker wants a form",
            "id_wall" => "The broker wants an identity document",
            // A new version of the tool can add a word. Show it as it is.
            other => other,
        }
    }

    /// True when the broker must still answer.
    pub fn is_waiting(&self) -> bool {
        matches!(
            self.state.as_str(),
            "sent" | "acknowledged" | "answered" | "suppressed"
        )
    }

    /// True when the broker did not answer in time. `now` is in seconds
    /// since 1970.
    pub fn is_late(&self, now: i64) -> bool {
        self.is_waiting() && self.due_at != 0 && self.due_at < now
    }
}

/// What a reply from a broker means.
#[derive(Debug, Clone, Deserialize)]
pub struct Reply {
    /// One word, for example "done" or "unclear".
    pub kind: String,
    meaning: String,
    /// The answer that the tool wrote. We need to know only if there is one,
    /// because we read the letter itself from the records.
    answer: Option<IgnoredAny>,
}

impl Reply {
    /// The meaning, in words for the user.
    pub fn text(&self) -> String {
        if self.kind == "unclear" {
            // The tool explains its commands here, and Retract has no commands.
            return "Retract cannot understand this reply. Read it yourself. Do not send \
                    an identity document, and do not open a link that you do not trust."
                .to_string();
        }
        // The tool ends some texts with its commands. Keep the part before them.
        let end = match self.kind.as_str() {
            "click_link" => self.meaning.find(" If the link fails, run"),
            _ => self.meaning.find(": run \"forms\""),
        };
        let mut text = self.meaning[..end.unwrap_or(self.meaning.len())].to_string();
        if end.is_some() && self.kind != "click_link" {
            text.push('.');
        }
        text.replace("your send page", "the Emails page")
            .replace("your forms page", "the Forms page")
    }

    pub fn has_answer(&self) -> bool {
        self.answer.is_some()
    }
}

/// A reply that the tool found in the mailbox. The tool already recorded it.
#[derive(Debug, Clone, Deserialize)]
pub struct FoundReply {
    pub broker: String,
    /// `flatten` reads the fields of the reply from the same JSON object.
    #[serde(flatten)]
    pub reply: Reply,
}

/// The result of a check for late answers.
#[derive(Debug, Clone, Deserialize)]
pub struct LateCheck {
    reminders: Vec<Reminder>,
    pub complaints: Vec<Complaint>,
}

impl LateCheck {
    /// Where the user finds the new reminders, in words for the user.
    pub fn text(&self) -> String {
        let forms = self.reminders.iter().filter(|r| r.form.is_some()).count();
        let emails = self.reminders.len() - forms;
        let on_page = |count: usize, page: &str| match count {
            0 => None,
            1 => Some(format!("1 reminder is on the {page} page")),
            count => Some(format!("{count} reminders are on the {page} page")),
        };
        let parts = [on_page(emails, "Emails"), on_page(forms, "Forms")];
        match parts.into_iter().flatten().collect::<Vec<_>>().join(", ") {
            text if text.is_empty() => "No new reminders".into(),
            text => text,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct Reminder {
    /// The address of the form, if the broker has no email address.
    form: Option<String>,
}

/// A broker that the user can report to a regulator.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Complaint {
    pub broker: String,
    pub why: String,
    pub regulator: String,
    /// How to send the complaint, usually a web address.
    pub how: String,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn leaves_out_the_commands_of_the_tool() {
        let text = |kind: &str, meaning: &str| {
            let reply = json!({ "kind": kind, "meaning": meaning, "answer": null });
            serde_json::from_value::<Reply>(reply).unwrap().text()
        };
        assert_eq!(
            text(
                "use_form",
                "Use a form. It is on your forms page now: run \"forms\". If it asks for ID, stop."
            ),
            "Use a form. It is on the Forms page now."
        );
        assert_eq!(
            text("click_link", "Click it. If the link fails, run \"x\"."),
            "Click it."
        );
        assert_eq!(
            text("wants_id", "It is on your send page."),
            "It is on the Emails page."
        );
    }

    #[test]
    fn says_where_the_reminders_are() {
        let text = |reminders| {
            let check = json!({ "reminders": reminders, "complaints": [] });
            serde_json::from_value::<LateCheck>(check).unwrap().text()
        };
        assert_eq!(text(json!([])), "No new reminders");
        assert_eq!(
            text(json!([{ "ref": "a" }, { "form": "https://x" }, { "ref": "b" }])),
            "2 reminders are on the Emails page, 1 reminder is on the Forms page"
        );
    }
}
