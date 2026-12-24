//! The broker list.

use serde::Deserialize;

/// One data broker.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Broker {
    pub name: String,
    /// Empty when the broker takes requests only on its website.
    pub email: String,
    pub website: String,
    /// True when the broker is on a government registry.
    pub registered: bool,
}

/// The answer to a search.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SearchResult {
    /// All matches. This number can be larger than `brokers.len()`.
    pub matching: usize,
    pub brokers: Vec<Broker>,
}

/// What a download of the list did.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Download {
    /// Where the list came from, in words. The tool leaves it out for places
    /// that have their own list.
    pub from: Option<String>,
}

impl Download {
    /// True when no registry answered and the tool used its built-in list.
    pub fn is_offline(&self) -> bool {
        self.from.as_deref() == Some("the list shipped with this tool")
    }
}
