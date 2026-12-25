//! Shared logic for the Retract frontends (GTK and Qt).
//!
//! Retract does not write letters or read replies itself. The Python tool
//! `fuck-data-brokers` does that work. This library starts the tool as a
//! separate process and talks to it with JSON:
//!
//! * [`bundle`] has the tool itself, inside our program.
//! * [`backend`] starts and stops the process.
//! * [`rpc`] sends one JSON message and reads one JSON answer.
//! * [`status`], [`details`], [`brokers`], [`letters`], [`forms`] and
//!   [`requests`] have the data types.
//! * [`mail`] keeps the mail password in the password manager of the system.
//! * [`notice`] has the message about the early test version.
//! * [`places`] lists the places that the user can select.
//! * [`error`] lists everything that can go wrong.

pub mod backend;
pub mod brokers;
pub mod bundle;
pub mod details;
pub mod error;
mod file;
pub mod forms;
pub mod letters;
pub mod mail;
pub mod notice;
pub mod places;
pub mod requests;
pub mod rpc;
mod state;
pub mod status;

pub use backend::Backend;
pub use brokers::{Broker, Download, SearchResult, Standing};
pub use details::Details;
pub use error::{Error, Result};
pub use forms::Form;
pub use letters::{Delivery, Letter, SendInfo};
pub use mail::{MailInfo, Provider};
pub use requests::{Complaint, FoundReply, LateCheck, Reply, Request};
pub use status::Status;

/// The application ID. The Qt frontend will add `.Qt`.
pub const APP_ID: &str = "io.github.birdietx.Retract";
