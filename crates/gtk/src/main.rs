//! The GTK frontend of Retract.
//!
//! * `window` starts the back end and shows the window.
//! * `details` is the "Your details" page.
//! * `brokers` is the "Brokers" page.
//! * `letters` is the "Letters" page, and `letter` shows one letter.
//! * `sent` is the "Sent" page, and `request` shows one request.
//! * `context` has the parts that the pages share.

mod brokers;
mod context;
mod details;
mod letter;
mod letters;
mod request;
mod sent;
mod window;

use adw::prelude::*;
use gtk::glib;

fn main() -> glib::ExitCode {
    let app = adw::Application::builder()
        .application_id(retract_core::APP_ID)
        .build();
    app.connect_activate(window::present);
    app.run()
}
