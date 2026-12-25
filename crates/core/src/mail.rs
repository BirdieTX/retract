//! The mail account of the user.
//!
//! The password is never in a file of Retract. The password manager of the
//! system keeps it: GNOME Keyring, KWallet, or the Windows Credential Manager.

use keyring::Entry;
use serde::{Deserialize, Serialize};

use crate::APP_ID;
use crate::error::{Error, Result};

/// What we know about the mail provider of an address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Provider {
    /// Retract knows the servers.
    Known {
        smtp: &'static str,
        imap: &'static str,
    },
    /// Outlook.com accepts only the sign-in page of Microsoft, not a password.
    Microsoft,
    /// The user must enter the servers.
    Unknown,
}

impl Provider {
    pub fn of(email: &str) -> Self {
        let domain = email.rsplit('@').next().unwrap_or_default().to_lowercase();
        let (smtp, imap) = match domain.trim() {
            "gmail.com" | "googlemail.com" => ("smtp.gmail.com", "imap.gmail.com"),
            "yahoo.com" => ("smtp.mail.yahoo.com", "imap.mail.yahoo.com"),
            "icloud.com" | "me.com" => ("smtp.mail.me.com", "imap.mail.me.com"),
            "outlook.com" | "hotmail.com" | "live.com" => return Provider::Microsoft,
            _ => return Provider::Unknown,
        };
        Provider::Known { smtp, imap }
    }

    /// What the user must do, in words for the user.
    pub fn help(&self) -> &'static str {
        match self {
            Provider::Known { .. } => {
                "Use an app password, not your usual password. You can make one in the \
                 security settings of your email account. Your provider can ask you to \
                 turn on two-step sign-in first."
            }
            Provider::Microsoft => {
                "Outlook.com, Hotmail and Live do not accept a password from other apps. \
                 Retract cannot connect to this account. You can continue to copy the \
                 emails and paste the replies."
            }
            Provider::Unknown => {
                "Retract does not know your provider. Its help pages show the names of the \
                 IMAP and SMTP servers. If your provider has app passwords, use one."
            }
        }
    }
}

/// What the "Email account" window shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailInfo {
    pub email: String,
    pub provider: Provider,
    /// True when the password manager has a password for this address.
    pub connected: bool,
}

impl MailInfo {
    /// True when the user can connect this account now.
    pub fn can_connect(&self) -> bool {
        !self.connected && self.provider != Provider::Microsoft
    }
}

/// The data that we need to connect. It has no `Debug`, so that a mistake in
/// our code cannot print the password.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct MailAccount {
    pub email: String,
    pub password: String,
    /// A name such as "smtp.example.com", or "smtp.example.com:465".
    pub smtp: String,
    pub imap: String,
}

impl MailAccount {
    /// Checks the data from the user. The servers are only for a provider that
    /// we do not know.
    pub fn new(email: &str, password: &str, smtp: &str, imap: &str) -> Result<Self> {
        let (smtp, imap) = match Provider::of(email) {
            Provider::Known { smtp, imap } => (smtp, imap),
            Provider::Unknown => (smtp.trim(), imap.trim()),
            provider @ Provider::Microsoft => return refuse(provider.help()),
        };
        if !is_server(smtp) || !is_server(imap) {
            return refuse("Enter the names of both servers, for example imap.example.com.");
        }
        // Google shows its app passwords with spaces, but they are not part of
        // the password.
        let password = if imap == "imap.gmail.com" {
            password.replace(' ', "")
        } else {
            password.to_string()
        };
        if password.is_empty() {
            return refuse("Enter the password.");
        }
        Ok(MailAccount {
            email: email.to_string(),
            password,
            smtp: smtp.to_string(),
            imap: imap.to_string(),
        })
    }

    /// Gets the account from the password manager. The system can ask the user
    /// to unlock it, so this can take some time.
    pub fn load(email: &str) -> Result<Option<Self>> {
        match entry(email)?.get_password() {
            Ok(text) => Ok(Some(serde_json::from_str(&text)?)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(problem(error)),
        }
    }

    pub fn save(&self) -> Result<()> {
        // One entry has everything, so there is no second place to clean up.
        let text = serde_json::to_string(self)?;
        entry(&self.email)?.set_password(&text).map_err(problem)
    }

    pub fn delete(email: &str) -> Result<()> {
        match entry(email)?.delete_credential() {
            // It is not there, and that is what the user wants.
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(problem(error)),
        }
    }
}

fn entry(email: &str) -> Result<Entry> {
    Entry::new(APP_ID, &email.to_lowercase()).map_err(problem)
}

fn problem(error: keyring::Error) -> Error {
    Error::Refused(format!(
        "Cannot use the password manager of your system: {error}"
    ))
}

fn refuse<T>(reason: &str) -> Result<T> {
    Err(Error::Refused(reason.to_string()))
}

/// A server name, with or without ":" and a port number.
fn is_server(text: &str) -> bool {
    let (name, port) = text.split_once(':').unwrap_or((text, "993"));
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    !name.is_empty() && name.chars().all(is_name) && port.parse::<u16>().is_ok_and(|p| p > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_large_providers() {
        assert!(matches!(
            Provider::of("Me@GMAIL.com"),
            Provider::Known {
                imap: "imap.gmail.com",
                ..
            }
        ));
        assert_eq!(Provider::of("me@outlook.com"), Provider::Microsoft);
        assert_eq!(Provider::of("me@example.com"), Provider::Unknown);
        // The end of the address is important, not a part of it.
        assert_eq!(Provider::of("me@gmail.com.example"), Provider::Unknown);
    }

    #[test]
    fn checks_the_data_from_the_user() {
        let account = MailAccount::new("me@gmail.com", "abcd efgh", "", "")
            .ok()
            .unwrap();
        assert_eq!(account.password, "abcdefgh");
        assert_eq!(account.smtp, "smtp.gmail.com");

        let new = |password, imap| {
            MailAccount::new("me@example.com", password, "smtp.example.com:465", imap)
        };
        assert!(new("a b", "imap.example.com").is_ok_and(|a| a.password == "a b"));
        assert!(new("", "imap.example.com").is_err());
        for bad in [
            "",
            "https://example.com",
            "imap.example.com:",
            "imap.example.com:99999",
            "a b",
        ] {
            assert!(new("x", bad).is_err(), "{bad}");
        }
        assert!(MailAccount::new("me@live.com", "x", "a.b", "a.b").is_err());
    }
}
