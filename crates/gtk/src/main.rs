//! The GTK frontend of Retract.
//!
//! * `window` starts the back end and shows the window.
//! * `details` is the "Your details" page.
//! * `brokers` is the "Brokers" page.
//! * `letters` is the "Emails" page, and `letter` shows one letter.
//! * `forms` is the "Forms" page, and `form` shows one website form.
//! * `sent` is the "Sent" page, and `request` shows one request.
//! * `mail` is the "Email account" dialog.
//! * `context` has the parts that the pages share.

mod brokers;
mod context;
mod details;
mod form;
mod forms;
mod letter;
mod letters;
mod mail;
mod request;
mod sent;
mod window;

use adw::prelude::*;
use gtk::{gio, glib};

fn main() -> glib::ExitCode {
    gio::resources_register_include!("icons.gresource").expect("the icons are in the program");

    let app = adw::Application::builder()
        .application_id(retract_core::APP_ID)
        .build();
    // Wayland desktops take this icon from the .desktop file. X11 uses this one.
    app.connect_startup(|_| gtk::Window::set_default_icon_name(retract_core::APP_ID));
    app.connect_activate(window::present);
    app.run()
}
