//! The details of the user that go into a letter.

use serde::Deserialize;
use serde_json::{Value, json};

/// The tool leaves out some fields when they are empty. `serde(default)` gives
/// those fields their default value: an empty text or `false`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Details {
    pub name: String,
    pub email: String,
    pub city: String,
    pub region: String,
    pub country: String,
    /// A code from [`crate::places::PLACES`].
    pub place: String,
    /// Other addresses that brokers can have, with commas between them.
    pub email2: String,
    /// True when `email` is only for privacy requests.
    pub reply_only: bool,
}

/// The part of `state.json` that we read.
#[derive(Deserialize)]
pub(crate) struct StateFile {
    pub profile: Option<Details>,
}

impl Details {
    /// The tool takes text only, so `true` becomes "yes".
    pub(crate) fn to_arguments(&self) -> Value {
        json!({
            "name": self.name,
            "email": self.email,
            "city": self.city,
            "region": self.region,
            "country": self.country,
            "place": self.place,
            "email2": self.email2,
            "reply_only": if self.reply_only { "yes" } else { "no" },
        })
    }
}
