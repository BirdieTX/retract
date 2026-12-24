//! Shared logic for the Retract frontends (GTK and Qt).
//!
//! Retract does not write letters or read replies itself. The Python tool
//! `fuck-data-brokers` does that work. This library starts the tool as a
//! separate process and talks to it with JSON:
//!
//! * [`backend`] starts and stops the process.
//! * [`rpc`] sends one JSON message and reads one JSON answer.
//! * [`status`] has the data type for the first answer that we use.
//! * [`error`] lists everything that can go wrong.

pub mod backend;
pub mod error;
pub mod rpc;
pub mod status;

pub use backend::{Backend, Mode};
pub use error::{Error, Result};
pub use status::Status;
