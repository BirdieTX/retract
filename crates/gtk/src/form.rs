//! The dialog for one website form.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::{Backend, Form, Result};

use crate::forms::{self, Page};
use crate::sent;

/// Opens the dialog in the window that contains `parent`.
pub fn present(parent: &adw::ActionRow, page: &Rc<Page>, form: &Form) {
    let content = adw::PreferencesPage::new();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&content));
    let dialog = adw::Dialog::builder()
        .title(&form.broker)
        .content_width(560)
        .content_height(640)
        .child(&view)
        .build();

    content.add(&open_group(form));
    content.add(&copy_group(form));
    content.add(&result_group(&dialog, page, form));
    dialog.present(Some(parent));
}

fn open_group(form: &Form) -> adw::PreferencesGroup {
    let open = row_button("Open");
    open.add_css_class("suggested-action");
    let link = form.url.clone();
    open.connect_clicked(move |open| {
        let (open, link) = (open.clone(), link.clone());
        glib::spawn_future_local(async move {
            let window = open.root().and_downcast::<gtk::Window>();
            let result = gtk::UriLauncher::new(&link)
                .launch_future(window.as_ref())
                .await;
            if let Err(error) = result {
                open.set_label("No browser opened");
                eprintln!("Cannot open the browser: {error}");
            }
        });
    });
    let row = sent::plain_row("Website", &form.url);
    row.set_subtitle_selectable(true);
    row.add_suffix(&open);

    let group = adw::PreferencesGroup::builder()
        .title("1. Open the form")
        .description(
            "Make sure that the page is for privacy requests. Do not use a form to sign up \
             or to start a trial.",
        )
        .build();
    if !form.instructions.is_empty() {
        group.add(&sent::plain_row("About this form", &form.instructions));
    }
    group.add(&row);
    group
}

fn copy_group(form: &Form) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("2. Fill it in")
        .description(
            "Copy only what the form asks for. If you can choose, select “delete” and “do not \
             sell or share”.",
        )
        .build();
    for (label, value) in &form.details {
        let row = sent::plain_row(label, value);
        row.add_css_class("property");
        row.add_suffix(&copy_button(value));
        group.add(&row);
    }

    let text = gtk::Label::builder()
        .label(&form.text)
        .selectable(true)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .xalign(0.0)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    let row = adw::ExpanderRow::builder().title("Request text").build();
    row.add_suffix(&copy_button(&form.text));
    row.add_row(&text);
    group.add(&row);
    group
}

fn result_group(dialog: &adw::Dialog, page: &Rc<Page>, form: &Form) -> adw::PreferencesGroup {
    let submitted = row_button("Submitted");
    submitted.add_css_class("suggested-action");
    submitted.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[strong(rename_to = reference)]
        form.reference,
        move |_| {
            let reference = reference.clone();
            glib::spawn_future_local(async move {
                let job = move |b: &mut Backend| b.mark_submitted(&reference);
                if change(&dialog, &page, job).await.is_some() {
                    page.context.toast("The request is on the Sent page");
                }
            });
        }
    ));
    let submitted_row = sent::plain_row(
        "I submitted the form",
        "Moves the request to the Sent page. The broker must answer in time.",
    );
    submitted_row.add_suffix(&submitted);

    let refuse = row_button("Refuse");
    refuse.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[strong(rename_to = reference)]
        form.reference,
        move |_| {
            let reference = reference.clone();
            glib::spawn_future_local(async move {
                // The dialog closes, so show the message in the window.
                let window = dialog.root();
                let job = move |b: &mut Backend| b.refuse_id(&reference);
                if let Some(reply) = change(&dialog, &page, job).await {
                    let message =
                        adw::AlertDialog::new(Some("Do not send your ID"), Some(&reply.text()));
                    message.add_response("close", "Close");
                    message.present(window.as_ref());
                }
            });
        }
    ));
    let refuse_row = sent::plain_row(
        "The form wants a photo of your ID",
        "Close the form and do not send the photo. Retract tells you how to continue.",
    );
    refuse_row.add_suffix(&refuse);

    let skip = row_button("Skip");
    skip.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[strong(rename_to = broker)]
        form.broker,
        move |_| {
            let broker = broker.clone();
            glib::spawn_future_local(async move {
                let message = format!("Retract does not write to {broker}");
                let job = move |b: &mut Backend| b.skip_broker(&broker);
                if change(&dialog, &page, job).await.is_some() {
                    page.context.toast(&message);
                }
            });
        }
    ));
    let skip_row = sent::plain_row(
        "I do not want to use this form",
        "Skips this broker. You can end this on the Brokers page.",
    );
    skip_row.add_suffix(&skip);

    let group = adw::PreferencesGroup::builder()
        .title("3. Tell Retract the result")
        .build();
    group.add(&submitted_row);
    group.add(&refuse_row);
    group.add(&skip_row);
    group
}

/// Changes the records, closes the dialog and reads the list again. Gives
/// `None` if there was an error.
async fn change<T: Send + 'static>(
    dialog: &adw::Dialog,
    page: &Rc<Page>,
    job: impl FnOnce(&mut Backend) -> Result<T> + Send + 'static,
) -> Option<T> {
    // A second click must not start the same change again.
    dialog.set_sensitive(false);
    let result = page.context.run(job).await;
    dialog.close();
    forms::start_refresh(page);
    result
        .inspect_err(|error| page.context.show_error(error))
        .ok()
}

fn row_button(label: &str) -> gtk::Button {
    gtk::Button::builder()
        .label(label)
        .valign(gtk::Align::Center)
        .build()
}

fn copy_button(value: &str) -> gtk::Button {
    let button = row_button("Copy");
    let value = value.to_string();
    button.connect_clicked(move |button| {
        button.clipboard().set_text(&value);
        button.set_label("Copied");
    });
    button
}
