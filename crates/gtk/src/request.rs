//! The dialog that shows one request that is sent or removed.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::{Backend, Reply, Request, Result};

use crate::sent::{self, Page};

/// Opens the dialog in the window that contains `parent`.
pub fn present(parent: &adw::ActionRow, page: &Rc<Page>, request: &Request, is_removed: bool) {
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
    if is_removed {
        content.add(&removed_group(&dialog, page, request));
    } else {
        content.add(&reply_group(&dialog, page, request));
        content.add(&correct_group(&dialog, page, request));
    }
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
        .description("Paste the text of the email. Retract reads it on this computer only.")
        .build();
    group.add(&scroll);
    group.add(&read);
    group
}

/// Closes the dialog, because its data is old now, and shows the meaning.
fn show_meaning(dialog: &adw::Dialog, reply: &Reply) {
    let mut text = reply.text();
    if reply.has_answer() {
        text.push_str("\n\nThere is an answer for you to send on the Emails page.");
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
    let expander = adw::ExpanderRow::builder()
        .title(if request.is_form {
            "Show the text"
        } else {
            "Show the email"
        })
        .build();
    expander.add_row(&letter);
    group.add(&expander);
    group
}

/// The actions for a sent request.
fn correct_group(
    dialog: &adw::Dialog,
    page: &Rc<Page>,
    request: &Request,
) -> adw::PreferencesGroup {
    let undo = action_button("Undo");
    undo.set_sensitive(request.can_undo);
    undo.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[strong(rename_to = reference)]
        request.reference,
        #[strong(rename_to = is_form)]
        request.is_form,
        move |_| {
            let reference = reference.clone();
            glib::spawn_future_local(async move {
                if change(&dialog, &page, move |b| b.undo_sent(&reference)).await {
                    page.context.toast(if is_form {
                        "The form is on the Forms page again"
                    } else {
                        "The email is on the Emails page again"
                    });
                }
            });
        }
    ));
    let undo_row = sent::plain_row(
        if request.is_form {
            "I did not submit this form"
        } else {
            "I did not send this email"
        },
        match (request.can_undo, request.is_form) {
            (true, true) => "Moves the form back to the Forms page",
            (true, false) => "Moves the email back to the Emails page",
            (false, _) => "Not possible: Retract sent it, or there is a reply or a later email",
        },
    );
    undo_row.add_suffix(&undo);

    // This has no question first, because the user can undo it.
    let remove = action_button("Remove");
    remove.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[strong(rename_to = reference)]
        request.reference,
        move |_| {
            glib::spawn_future_local(remove_request(dialog, page, reference.clone()));
        }
    ));
    let remove_row = sent::plain_row(
        "Remove this request",
        "Moves it to the removed requests. You can restore it.",
    );
    remove_row.add_suffix(&remove);

    let group = adw::PreferencesGroup::builder()
        .title("Correct the record")
        .build();
    group.add(&undo_row);
    group.add(&remove_row);
    group
}

/// The actions for a removed request.
fn removed_group(
    dialog: &adw::Dialog,
    page: &Rc<Page>,
    request: &Request,
) -> adw::PreferencesGroup {
    let restore = action_button("Restore");
    restore.add_css_class("suggested-action");
    restore.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[strong(rename_to = reference)]
        request.reference,
        move |_| {
            let reference = reference.clone();
            glib::spawn_future_local(async move {
                if change(&dialog, &page, move |b| b.restore_request(&reference)).await {
                    page.context.toast("The request is restored");
                }
            });
        }
    ));
    let restore_row = sent::plain_row(
        "Restore this request",
        "Do this if the broker writes to you again. Then you can paste the reply.",
    );
    restore_row.add_suffix(&restore);

    // "…" tells the user that there is a question before the action.
    let delete = action_button("Delete…");
    delete.add_css_class("destructive-action");
    delete.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[strong(rename_to = reference)]
        request.reference,
        move |_| {
            let reference = reference.clone();
            glib::spawn_future_local(async move {
                if confirm_delete(&dialog).await
                    && change(&dialog, &page, move |b| b.delete_removed(&reference)).await
                {
                    page.context.toast("The request is deleted");
                }
            });
        }
    ));
    let delete_row = sent::plain_row(
        "Delete permanently",
        "Retract can then write to this broker again",
    );
    delete_row.add_suffix(&delete);

    let group = adw::PreferencesGroup::builder()
        .title("This request is removed")
        .build();
    group.add(&restore_row);
    group.add(&delete_row);
    group
}

fn action_button(label: &str) -> gtk::Button {
    gtk::Button::builder()
        .label(label)
        .valign(gtk::Align::Center)
        .build()
}

/// Changes a request, closes the dialog, and shows the new lists. Gives `true`
/// if the change worked.
async fn change(
    dialog: &adw::Dialog,
    page: &Rc<Page>,
    job: impl FnOnce(&mut Backend) -> Result<()> + Send + 'static,
) -> bool {
    // A second click must not start the same change again.
    dialog.set_sensitive(false);
    let result = page.context.run(job).await;
    dialog.close();
    sent::start_refresh(page);
    match result {
        Ok(()) => true,
        Err(error) => {
            page.context.show_error(&error);
            false
        }
    }
}

/// Removes a request, then shows a message with an "Undo" button.
async fn remove_request(dialog: adw::Dialog, page: Rc<Page>, reference: String) {
    let removed = reference.clone();
    if !change(&dialog, &page, move |b| b.remove_request(&removed)).await {
        return;
    }
    let weak_page = Rc::downgrade(&page);
    page.context
        .toast_with_button("The request is removed", "Undo", move || {
            let Some(page) = weak_page.upgrade() else {
                return;
            };
            let reference = reference.clone();
            glib::spawn_future_local(async move {
                match page
                    .context
                    .run(move |b| b.restore_request(&reference))
                    .await
                {
                    Ok(()) => page.context.toast("The request is restored"),
                    Err(error) => page.context.show_error(&error),
                }
                sent::start_refresh(&page);
            });
        });
}

/// Asks the user, and gives `true` only for "Delete".
async fn confirm_delete(dialog: &adw::Dialog) -> bool {
    let question = adw::AlertDialog::new(
        Some("Delete permanently?"),
        Some(
            "Retract deletes the request and its history, and you cannot restore them. \
             Retract can then write a new email to this broker.",
        ),
    );
    question.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
    question.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    question.set_default_response(Some("cancel"));
    question.set_close_response("cancel");
    question.choose_future(Some(dialog)).await == "delete"
}
