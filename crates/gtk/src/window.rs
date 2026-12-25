//! The main window. It shows one of three things: a spinner while the back end
//! starts, an error, or the pages.

use adw::prelude::*;
use gtk::{gio, glib};
use retract_core::{Backend, Details, Error, Result, Status, bundle, notice};

use crate::context::Context;
use crate::{brokers, details, forms, letters, sent};

/// Shows the window. A second start of the app shows the first window.
pub fn present(app: &adw::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Retract")
        .default_width(900)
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
                Ok(start) => {
                    show_pages(&window, start);
                    if notice::must_show() {
                        show_notice(&window).await;
                    }
                }
                Err(error) => show_error(&window, &error),
            }
        }
    ));
}

/// Tells the user that this is an early test version.
async fn show_notice(window: &adw::ApplicationWindow) {
    let dialog = adw::AlertDialog::new(Some(notice::TITLE), Some(notice::TEXT));
    dialog.add_responses(&[("report", "Report a problem"), ("continue", "Continue")]);
    dialog.set_response_appearance("continue", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("continue"));
    dialog.set_close_response("continue");
    let answer = dialog.choose_future(Some(window)).await;
    notice::closed();
    if answer == "report" {
        // If there is no browser, the address is also in the "About" dialog.
        let _ = gtk::UriLauncher::new(notice::ISSUES)
            .launch_future(Some(window))
            .await;
    }
}

/// Everything that the pages need when they open.
struct Start {
    backend: Backend,
    status: Status,
    details: Option<Details>,
}

/// Starts Python and reads the first data. This runs on a different thread.
fn open() -> Result<Start> {
    let mut backend = Backend::open()?;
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
        .icon_name("retract-error-symbolic")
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

    let sent_page = sent::page(&context);
    let pages = adw::ViewStack::new();
    pages.add_titled_with_icon(
        &details::page(&context, start.details.unwrap_or_default(), &sent_page),
        Some("details"),
        "Your details",
        "retract-person-symbolic",
    );
    pages.add_titled_with_icon(
        &brokers::page(&context, start.status.brokers_known > 0),
        Some("brokers"),
        "Brokers",
        "retract-search-symbolic",
    );
    pages.add_titled_with_icon(
        &letters::page(&context),
        Some("letters"),
        "Emails",
        "retract-mail-symbolic",
    );
    pages.add_titled_with_icon(
        &forms::page(&context),
        Some("forms"),
        "Forms",
        "retract-form-symbolic",
    );
    pages.add_titled_with_icon(
        &sent_page.stack,
        Some("sent"),
        "Sent",
        "retract-send-symbolic",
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
    toasts.set_child(Some(&pages));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&toasts));

    // In a narrow window, the names of the pages move below their icons. "sp"
    // becomes larger when the user selects larger text.
    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        860.0,
        adw::LengthUnit::Sp,
    ));
    narrow.add_setter(
        &switcher,
        "policy",
        Some(&adw::ViewSwitcherPolicy::Narrow.to_value()),
    );
    let content = adw::BreakpointBin::builder()
        .width_request(360)
        .height_request(300)
        .child(&view)
        .build();
    content.add_breakpoint(narrow);
    window.set_content(Some(&content));
}

fn about_button() -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name("retract-about-symbolic")
        .tooltip_text("About Retract")
        .build();
    button.connect_clicked(|button| {
        let about = adw::AboutDialog::builder()
            .application_name("Retract")
            .application_icon(retract_core::APP_ID)
            .version(env!("CARGO_PKG_VERSION"))
            .developer_name("Birdie")
            .comments("Take your personal data back from data brokers.")
            .website(env!("CARGO_PKG_REPOSITORY"))
            .issue_url(notice::ISSUES)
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
