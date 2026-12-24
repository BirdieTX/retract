//! The dialog that shows one sent request.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::{Reply, Request};

use crate::sent::{self, Page};

/// Opens the dialog in the window that contains `parent`.
pub fn present(parent: &adw::ActionRow, page: &Rc<Page>, request: &Request) {
    let content = adw::PreferencesPage::new();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&content));
    let dialog = adw::Dialog::builder()
        .title(&request.broker)
        .content_width(560)
        .content_height(640)
        .child(&view)
        .build();

    content.add(&status_group(request));
    content.add(&reply_group(&dialog, page, request));
    content.add(&correct_group(&dialog, page, request));
    content.add(&history_group(request));
    dialog.present(Some(parent));
}

fn status_group(request: &Request) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::new();
    let add = |title: &str, value: &str| {
        let row = sent::plain_row(title, value);
        // This style makes the value larger than its title.
        row.add_css_class("property");
        row.set_subtitle_selectable(true);
        group.add(&row);
    };
    add("Status", request.state_text());
    if request.sent_at != 0 {
        add("Sent", &sent::date(request.sent_at));
    }
    if request.is_waiting() && request.due_at != 0 {
        add("Answer due", &sent::date(request.due_at));
    }
    if !request.their_reference.is_empty() {
        add("Their reference", &request.their_reference);
    }
    group
}

fn reply_group(dialog: &adw::Dialog, page: &Rc<Page>, request: &Request) -> adw::PreferencesGroup {
    let text = gtk::TextView::builder()
        .wrap_mode(gtk::WrapMode::WordChar)
        .accepts_tab(false)
        .top_margin(12)
        .bottom_margin(12)
        .left_margin(12)
        .right_margin(12)
        .build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .height_request(90)
        .child(&text)
        .css_classes(["card"])
        // Cut the white background at the round corners of the card.
        .overflow(gtk::Overflow::Hidden)
        .build();
    let read = gtk::Button::builder()
        .label("Read reply")
        .halign(gtk::Align::Center)
        .margin_top(12)
        .sensitive(false)
        .css_classes(["pill", "suggested-action"])
        .build();

    text.buffer().connect_changed(glib::clone!(
        #[weak]
        read,
        move |buffer| read.set_sensitive(buffer.char_count() > 0)
    ));
    read.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[weak]
        text,
        #[strong(rename_to = reference)]
        request.reference,
        move |read| {
            read.set_sensitive(false);
            let buffer = text.buffer();
            let (start, end) = buffer.bounds();
            let reply = buffer.text(&start, &end, false).to_string();
            let reference = reference.clone();
            let read = read.clone();
            glib::spawn_future_local(async move {
                let job = page
                    .context
                    .run(move |b| b.read_reply(&reference, &reply))
                    .await;
                match job {
                    Ok(reply) => {
                        show_meaning(&dialog, &reply);
                        sent::start_refresh(&page);
                    }
                    Err(error) => {
                        // Keep the text, so that the user can correct it.
                        read.set_sensitive(true);
                        show_message(&dialog, "Cannot read the reply", &error.to_string());
                    }
                }
            });
        }
    ));

    let group = adw::PreferencesGroup::builder()
        .title("Reply from the broker")
        .description("Paste the text of the mail. Retract reads it on this computer only.")
        .build();
    group.add(&scroll);
    group.add(&read);
    group
}

/// Closes the dialog, because its data is old now, and shows the meaning.
fn show_meaning(dialog: &adw::Dialog, reply: &Reply) {
    let mut text = reply.text();
    if reply.has_answer() {
        text.push_str("\n\nThere is an answer for you to send on the Letters page.");
    }
    show_message(dialog, "What the reply means", &text);
    dialog.close();
}

fn show_message(dialog: &adw::Dialog, title: &str, text: &str) {
    let message = adw::AlertDialog::new(Some(title), Some(text));
    message.add_response("close", "Close");
    // The window, not the dialog: the dialog can close before the message.
    message.present(dialog.root().as_ref());
}

fn history_group(request: &Request) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title("History").build();
    for line in &request.history {
        // Each line is a date, two spaces, and a text.
        let (date, text) = line.split_once("  ").unwrap_or(("", line));
        group.add(&sent::plain_row(text, date));
    }

    let letter = gtk::Label::builder()
        .label(format!("{}\n\n{}", request.subject, request.body))
        .selectable(true)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .xalign(0.0)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    let expander = adw::ExpanderRow::builder().title("Show the letter").build();
    expander.add_row(&letter);
    group.add(&expander);
    group
}

fn correct_group(
    dialog: &adw::Dialog,
    page: &Rc<Page>,
    request: &Request,
) -> adw::PreferencesGroup {
    let undo = gtk::Button::builder()
        .label("Undo")
        .valign(gtk::Align::Center)
        .sensitive(request.can_undo)
        .build();
    undo.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[strong(rename_to = reference)]
        request.reference,
        move |undo| {
            undo.set_sensitive(false);
            let reference = reference.clone();
            glib::spawn_future_local(async move {
                match page.context.run(move |b| b.undo_sent(&reference)).await {
                    Ok(()) => page
                        .context
                        .toast("The letter is on the Letters page again"),
                    Err(error) => page.context.show_error(&error),
                }
                dialog.close();
                sent::start_refresh(&page);
            });
        }
    ));
    let undo_row = sent::plain_row(
        "I did not send this letter",
        if request.can_undo {
            "Moves the letter back to the Letters page"
        } else {
            "Not possible: there is a reply or a later mail"
        },
    );
    undo_row.add_suffix(&undo);

    let remove = gtk::Button::builder()
        .label("Remove…")
        .valign(gtk::Align::Center)
        .css_classes(["destructive-action"])
        .build();
    remove.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[strong(rename_to = reference)]
        request.reference,
        move |_| {
            let reference = reference.clone();
            glib::spawn_future_local(async move {
                if !confirm_remove(&dialog).await {
                    return;
                }
                match page
                    .context
                    .run(move |b| b.remove_request(&reference))
                    .await
                {
                    Ok(()) => page.context.toast("The request is removed"),
                    Err(error) => page.context.show_error(&error),
                }
                dialog.close();
                sent::start_refresh(&page);
            });
        }
    ));
    let remove_row = sent::plain_row("Remove this request", "Deletes the record and its history");
    remove_row.add_suffix(&remove);

    let group = adw::PreferencesGroup::builder()
        .title("Correct the record")
        .build();
    group.add(&undo_row);
    group.add(&remove_row);
    group
}

/// Asks the user, and gives `true` only for "Remove".
async fn confirm_remove(dialog: &adw::Dialog) -> bool {
    let question = adw::AlertDialog::new(
        Some("Remove this request?"),
        Some(
            "Retract deletes the record and its history. This does not stop a letter \
             that you sent. Retract can then write a new letter to this broker.",
        ),
    );
    question.add_responses(&[("cancel", "Cancel"), ("remove", "Remove")]);
    question.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
    question.set_default_response(Some("cancel"));
    question.set_close_response("cancel");
    question.choose_future(Some(dialog)).await == "remove"
}
