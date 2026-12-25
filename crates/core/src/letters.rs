//! A letter to a broker.

/// A letter that is written but not sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    /// The name of the request, for example "req-1a2b3c4d".
    pub reference: String,
    /// `None` for the first letter. Later mail has a label, for example
    /// "reminder".
    pub label: Option<String>,
    /// The name of the broker.
    pub broker: String,
    /// The email address of the broker.
    pub to: String,
    pub subject: String,
    pub body: String,
}

impl Letter {
    /// The name that the tool needs to mark this letter as sent.
    pub fn mark(&self) -> String {
        match &self.label {
            Some(label) => format!("{}:{label}", self.reference),
            None => self.reference.clone(),
        }
    }

    /// A link that opens this letter in the mail app of the user.
    pub fn mail_link(&self) -> String {
        mail_link(&self.to, &self.subject)
    }

    /// What this letter is, in words for the user.
    pub fn kind(&self) -> &'static str {
        match self.label.as_deref() {
            None => "Request",
            Some("reminder") => "Reminder",
            Some("final-notice") => "Final notice",
            Some(_) => "Answer",
        }
    }
}

/// The result when Retract sends a letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Sent,
    /// The mail server says that the address of the broker does not exist.
    NoSuchAddress,
}

/// What the user must know before a letter goes out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendInfo {
    /// The email address of the user.
    pub from: String,
    /// True when Retract can send the letter itself.
    pub direct: bool,
}

impl SendInfo {
    /// The lines above the text of a letter. They show where it goes.
    pub fn header(&self, letter: &Letter) -> String {
        let (from, to, subject) = (&self.from, &letter.to, &letter.subject);
        format!("From: {from}\nTo: {to}\nSubject: {subject}")
    }

    /// A text for the user when an email app must send the letter.
    pub fn note(&self) -> Option<String> {
        if self.direct {
            return None;
        }
        Some(format!(
            "Your email app can use a different address. Send the email from {}, because \
             Retract looks for the replies there. If you connect your email account on the \
             Your details page, Retract sends the email for you.",
            self.from
        ))
    }

    /// The question before Retract sends a letter.
    pub fn question(&self, letter: &Letter) -> String {
        let mut text = format!(
            "Retract sends it from {} to {}. You cannot take it back.",
            self.from, letter.to
        );
        if letter.label.is_none() {
            text.push_str(
                " This company possibly does not have your data yet, and the email gives it \
                 your name and email address.",
            );
        }
        text
    }
}

/// A link that opens a new mail with the address and the subject.
///
/// The body is not in the link. A letter is longer than some mail apps accept,
/// and they cut the text without a warning. The frontend copies the body to
/// the clipboard instead.
fn mail_link(to: &str, subject: &str) -> String {
    format!("mailto:{}?subject={}", encode(to), encode(subject))
}

/// Changes each byte that has a meaning in a link to "%" and its number.
fn encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'@' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_keeps_special_characters() {
        assert_eq!(
            mail_link("a+b@example.com", "Zoë & co [req-1]?"),
            "mailto:a%2Bb@example.com?subject=Zo%C3%AB%20%26%20co%20%5Breq-1%5D%3F"
        );
    }
}
