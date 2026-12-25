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
    /// The words of the tool, for example "not asked yet". Use
    /// [`Broker::standing`].
    pub status: String,
    // The tool does not send the next two fields, so they are `false` until
    // the back end sets them.
    /// True when the user removed the request to this broker.
    #[serde(skip)]
    pub removed: bool,
    /// True when the broker has no data about people from the user's place.
    #[serde(skip)]
    pub elsewhere: bool,
}

/// What the user did with a broker, or can do with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// The user did nothing yet.
    New,
    /// Retract writes to this broker only if the user selects it.
    OnlyIfSelected,
    /// The broker has no email address, only a website form.
    OnlyForm,
    /// The broker has data only about people from other places.
    Elsewhere,
    /// A letter is written but not sent.
    Written,
    /// The text for the website form is written, but the user did not submit it.
    FormWritten,
    /// A request was sent.
    Asked,
    Skipped,
    /// The user removed the request.
    Removed,
    /// Retract cannot do anything with this broker.
    Other,
}

impl Standing {
    pub fn can_write(self) -> bool {
        matches!(self, Standing::New | Standing::OnlyIfSelected)
    }

    pub fn can_write_form(self) -> bool {
        self == Standing::OnlyForm
    }

    pub fn can_skip(self) -> bool {
        use Standing::*;
        matches!(self, New | OnlyForm | Written | FormWritten)
    }

    pub fn can_stop_skipping(self) -> bool {
        self == Standing::Skipped
    }
}

impl Broker {
    /// Changes the words of the tool to something that we can use in `match`.
    /// A test with the tool shows us if its words change.
    pub fn standing(&self) -> Standing {
        let is = |start: &str| self.status.starts_with(start);
        if self.removed {
            Standing::Removed
        } else if is("skipped by you") {
            Standing::Skipped
        } else if is("already asked") {
            Standing::Asked
        } else if is("letter written") {
            Standing::Written
        } else if is("form sheet written") {
            Standing::FormWritten
        } else if is("phone company") || is("off the list") {
            Standing::Other
        } else if self.elsewhere {
            Standing::Elsewhere
        } else if self.email.is_empty() {
            Standing::OnlyForm
        } else if is("sells work contacts") || is("platform") {
            Standing::OnlyIfSelected
        } else if is("not asked yet") {
            Standing::New
        } else {
            Standing::Other
        }
    }

    /// What the list shows below the name, in words for the user.
    pub fn text(&self) -> String {
        let mut lines = Vec::new();
        if !self.email.is_empty() {
            lines.push(self.email.as_str());
        }
        if self.registered {
            lines.push("On a government registry");
        }
        lines.extend(match self.standing() {
            Standing::New => None,
            Standing::OnlyIfSelected if self.status.starts_with("platform") => {
                Some("Large platform: gets an email only if you click \"Write email\"")
            }
            Standing::OnlyIfSelected => {
                Some("Sells work contacts: gets an email only if you click \"Write email\"")
            }
            Standing::OnlyForm => Some("Takes requests only on its website"),
            Standing::Elsewhere => Some("Has data only about people from other places"),
            Standing::Written => Some("Your email is on the Emails page, not sent yet"),
            Standing::FormWritten => Some("The form is on the Forms page, not submitted yet"),
            Standing::Asked => Some("You sent a request. See the Sent page"),
            Standing::Skipped => Some("Skipped: Retract does not write to this broker"),
            Standing::Removed => {
                Some("You removed the request. You can restore it on the Sent page")
            }
            Standing::Other if self.status.starts_with("phone company") => {
                Some("Phone company: Retract does not write to it")
            }
            Standing::Other => Some("Retract does not write to this broker"),
        });
        lines.join("\n")
    }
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
