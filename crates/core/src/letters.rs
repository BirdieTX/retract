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

/// A link that opens a new mail with the address and the subject.
///
/// The body is not in the link. A letter is longer than some mail apps accept,
/// and they cut the text without a warning. The frontend copies the body to
/// the clipboard instead.
pub(crate) fn mail_link(to: &str, subject: &str) -> String {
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
