//! The answer to "where do things stand?".

use std::collections::BTreeMap;

use serde::Deserialize;

/// The parts of the `fdb_status` answer that Retract uses. Serde ignores the
/// other fields, so a new field in the Python tool does not break us.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Status {
    /// The name of the user. It is empty before the first setup.
    #[serde(rename = "you")]
    pub name: String,
    pub brokers_known: u32,
    pub brokers_with_email: u32,
    pub requests: u32,
    /// The number of requests in each state, for example "sent".
    pub by_state: BTreeMap<String, u32>,
    pub overdue: u32,
}

impl Status {
    pub fn is_set_up(&self) -> bool {
        !self.name.is_empty()
    }
}
