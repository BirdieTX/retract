//! The website form of a broker that does not take requests by email.
//!
//! Retract never fills in or submits a form. The user opens the page, pastes the
//! text and submits it.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value};

/// A form that the user did not submit yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    /// The name of the request, for example "req-1a2b3c4d".
    pub reference: String,
    /// The name of the broker.
    pub broker: String,
    /// The address of the form. It always starts with "https://".
    pub url: String,
    /// What is special about this form. It is empty for most forms.
    pub instructions: String,
    /// The details that the form can ask for: a label and a value.
    pub details: Vec<(&'static str, String)>,
    /// The text of the request.
    pub text: String,
}

impl Form {
    /// The name of the website, for example "example.com".
    pub fn website(&self) -> &str {
        let address = self.url.trim_start_matches("https://");
        address.split('/').next().unwrap_or(address)
    }
}

/// The same form, with the names that the tool uses.
#[derive(Deserialize)]
pub(crate) struct Answer {
    #[serde(rename = "ref")]
    reference: String,
    broker: String,
    form_page: String,
    /// The key is a language.
    #[serde(default)]
    instructions: BTreeMap<String, String>,
    /// The tool explains here why the user must enter the details alone.
    #[serde(default)]
    verification: Option<String>,
    #[serde(default)]
    enter: Map<String, Value>,
}

impl Answer {
    /// Gives `None` if there is no safe address to open.
    pub(crate) fn into_form(self) -> Option<Form> {
        if !self.form_page.starts_with("https://") {
            return None;
        }
        let mut instructions: Vec<String> = self.instructions.into_values().collect();
        if self.verification.is_some() {
            instructions.push(
                "Enter your own details on the website. Paste the text only if the page has \
                 a box for it."
                    .into(),
            );
        }
        let mut text = String::new();
        let mut details = Vec::new();
        for (name, value) in &self.enter {
            let value = value.as_str().unwrap_or_default().to_string();
            match label(name) {
                _ if value.is_empty() => {}
                Some(label) => details.push((label, value)),
                None if name == "request_text" => text = value,
                // A new version of the tool can add a field. Do not guess.
                None => {}
            }
        }
        Some(Form {
            reference: self.reference,
            broker: self.broker,
            url: self.form_page,
            instructions: instructions.join(" "),
            details,
            text,
        })
    }
}

fn label(name: &str) -> Option<&'static str> {
    Some(match name {
        "name" => "Full legal name",
        "email" => "Email address",
        "city" => "City or town",
        "region" => "State, province or county",
        "country" => "Country",
        // "email2", "email3" and so on.
        _ if name.starts_with("email") => "Other email address",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_the_answer_of_the_tool() {
        let answer = |page: &str| -> Answer {
            serde_json::from_value(json!({
                "ref": "req-1", "broker": "Alpha", "form_page": page,
                "enter": { "name": "Zoë", "email": "z@example.com", "city": "", "new": "x",
                           "request_text": "Delete it." }
            }))
            .unwrap()
        };
        let form = answer("https://example.com/form").into_form().unwrap();
        assert_eq!(form.text, "Delete it.");
        assert_eq!(form.website(), "example.com");
        assert_eq!(
            form.details,
            [
                ("Full legal name", "Zoë".to_string()),
                ("Email address", "z@example.com".to_string())
            ]
        );
        assert!(answer("http://example.com").into_form().is_none());
        assert!(answer("").into_form().is_none());
    }
}
