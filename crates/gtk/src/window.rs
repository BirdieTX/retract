//! The main window. It shows one of three things: a spinner while the back end
//! starts, an error, or the pages.

use adw::prelude::*;
use gtk::{gio, glib};
use retract_core::{Backend, Details, Error, Mode, Result, Status, bundle};

use crate::context::Context;
use crate::{brokers, details, letters, sent};

/// Shows the window. A second start of the app shows the first window.
pub fn present(app: &adw::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Retract")
        .default_width(720)
        .default_height(700)
        .build();
    start_backend(&window);
    window.present();
}

fn start_backend(window: &adw::ApplicationWindow) {
    show_spinner(window);
    glib::spawn_future_local(glib::clone!(
        #[weak]
        window,
        async move {
            let result = gio::spawn_blocking(open)
                .await
                .expect("open does not panic");
            match result {
                Ok(start) => show_pages(&window, start),
                Err(error) => show_error(&window, &error),
            }
        }
    ));
}

/// Everything that the pages need when they open.
struct Start {
    backend: Backend,
    status: Status,
    details: Option<Details>,
}

/// Starts Python and reads the first data. This runs on a different thread.
fn open() -> Result<Start> {
    // The window uses test mode only for now.
    let mut backend = Backend::start(Mode::test()?)?;
    let status = backend.status()?;
    let details = backend.details()?;
    Ok(Start {
        backend,
        status,
        details,
    })
}

fn show_spinner(window: &adw::ApplicationWindow) {
    let spinner = gtk::Spinner::builder()
        .spinning(true)
        .width_request(32)
        .height_request(32)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .build();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&spinner));
    window.set_content(Some(&view));
}

pub fn show_error(window: &adw::ApplicationWindow, error: &Error) {
    let button = gtk::Button::builder()
        .label("Try again")
        .halign(gtk::Align::Center)
        .css_classes(["pill", "suggested-action"])
        .build();
    button.connect_clicked(glib::clone!(
        #[weak]
        window,
        move |_| start_backend(&window)
    ));

    let page = adw::StatusPage::builder()
        .icon_name("dialog-error-symbolic")
        .title("Retract cannot continue")
        // The description uses markup, so change "&" and "<" in the error.
        .description(glib::markup_escape_text(&error.to_string()))
        .child(&button)
        .build();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&page));
    window.set_content(Some(&view));
}

fn show_pages(window: &adw::ApplicationWindow, start: Start) {
    let toasts = adw::ToastOverlay::new();
    let context = Context::new(start.backend, window, &toasts);

    let pages = adw::ViewStack::new();
    pages.add_titled_with_icon(
        &details::page(&context, start.details.unwrap_or_default()),
        Some("details"),
        "Your details",
        "avatar-default-symbolic",
    );
    pages.add_titled_with_icon(
        &brokers::page(&context, start.status.brokers_known > 0),
        Some("brokers"),
        "Brokers",
        "system-search-symbolic",
    );
    pages.add_titled_with_icon(
        &letters::page(&context),
        Some("letters"),
        "Emails",
        "mail-unread-symbolic",
    );
    pages.add_titled_with_icon(
        &sent::page(&context),
        Some("sent"),
        "Sent",
        "mail-send-symbolic",
    );
    // A user who is set up does not need the form first.
    if start.status.is_set_up() {
        pages.set_visible_child_name("brokers");
    }

    let switcher = adw::ViewSwitcher::builder()
        .stack(&pages)
        .policy(adw::ViewSwitcherPolicy::Wide)
        .build();
    let header = adw::HeaderBar::builder().title_widget(&switcher).build();
    header.pack_start(&about_button());
    let banner = adw::Banner::builder()
        .title("Test mode: separate data, and emails go only to you")
        .revealed(true)
        .build();

    toasts.set_child(Some(&pages));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.add_top_bar(&banner);
    view.set_content(Some(&toasts));
    window.set_content(Some(&view));
}

fn about_button() -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name("help-about-symbolic")
        .tooltip_text("About Retract")
        .build();
    button.connect_clicked(|button| {
        let about = adw::AboutDialog::builder()
            .application_name("Retract")
            .version(env!("CARGO_PKG_VERSION"))
            .developer_name("BirdieTX")
            .comments("Take your personal data back from data brokers.")
            .website(env!("CARGO_PKG_REPOSITORY"))
            .license_type(gtk::License::Apache20)
            .build();
        // The authors of the back end require that we show their license.
        about.add_legal_section(
            &format!("f*ck_data_brokers {}", bundle::version()),
            None,
            gtk::License::Custom,
            Some(&glib::markup_escape_text(&bundle::license())),
        );
        about.present(Some(button));
    });
    button
}
