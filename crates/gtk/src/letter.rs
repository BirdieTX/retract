//! The dialog that shows one letter.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::{Delivery, Letter, SendInfo};

use crate::letters::{self, Page};

/// Reads what the dialog needs, then opens it in the window with `parent`.
pub fn present(parent: &adw::ActionRow, page: &Rc<Page>, letter: &Letter) {
    let (parent, page, letter) = (parent.clone(), Rc::clone(page), letter.clone());
    glib::spawn_future_local(async move {
        match page.context.run(|b| b.send_info()).await {
            Ok(info) => dialog(&page, &letter, &info).present(Some(&parent)),
            Err(error) => page.context.show_error(&error),
        }
    });
}

fn dialog(page: &Rc<Page>, letter: &Letter, info: &SendInfo) -> adw::Dialog {
    let main = gtk::Button::builder()
        .label(if info.direct {
            "Send…"
        } else {
            "Copy and open email app"
        })
        .css_classes(["suggested-action"])
        .hexpand(true)
        .build();
    let sent = gtk::Button::builder()
        .label("Mark as sent")
        .tooltip_text("Use this if you sent the email yourself")
        .hexpand(true)
        .build();
    let buttons = gtk::Box::builder()
        .spacing(12)
        .homogeneous(true)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    buttons.append(&main);
    buttons.append(&sent);

    // An error stays here, so that the user can read it.
    let note = gtk::Label::builder()
        .label(info.note().unwrap_or_default())
        .visible(!info.direct)
        .wrap(true)
        .xalign(0.0)
        .margin_top(12)
        .margin_start(18)
        .margin_end(18)
        .build();
    // The note is not in the bottom bar. A bar does not get more height for a
    // text with more than one line, and then it cuts off the buttons.
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&letter_text(letter, info));
    content.append(&note);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&content));
    view.add_bottom_bar(&buttons);

    let dialog = adw::Dialog::builder()
        .title(&letter.broker)
        .content_width(560)
        .content_height(620)
        .child(&view)
        .build();

    main.connect_clicked(glib::clone!(
        #[weak]
        page,
        #[weak]
        dialog,
        #[weak]
        buttons,
        #[weak]
        note,
        #[strong]
        letter,
        #[strong]
        info,
        move |button| {
            if !info.direct {
                // The mail app needs the text, so copy it before the app opens.
                button.clipboard().set_text(&letter.body);
            }
            let (button, letter, info) = (button.clone(), letter.clone(), info.clone());
            glib::spawn_future_local(async move {
                if !info.direct {
                    open_mail(&button, &letter).await;
                } else if confirm_send(&dialog, &letter, &info).await {
                    buttons.set_sensitive(false);
                    button.set_label("Sending…");
                    note.set_visible(false);
                    match send(&page, letter).await {
                        None => {
                            dialog.close();
                        }
                        Some(problem) => {
                            note.set_label(&problem);
                            note.add_css_class("error");
                            note.set_visible(true);
                        }
                    }
                    button.set_label("Send…");
                    buttons.set_sensitive(true);
                }
            });
        }
    ));
    sent.connect_clicked(glib::clone!(
        #[weak]
        page,
        #[weak]
        dialog,
        #[strong]
        letter,
        move |button| {
            button.set_sensitive(false);
            let letter = letter.clone();
            glib::spawn_future_local(async move {
                mark_sent(&page, letter).await;
                dialog.close();
            });
        }
    ));
    // Without this, the letter gets the focus: GTK selects all the text and
    // scrolls to the end.
    dialog.set_focus(Some(&main));
    dialog
}

fn letter_text(letter: &Letter, info: &SendInfo) -> gtk::ScrolledWindow {
    let text = format!("{}\n\n{}", info.header(letter), letter.body);
    // `label` shows plain text. Only `set_markup` reads "&" and "<".
    let label = gtk::Label::builder()
        .label(text)
        .selectable(true)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .xalign(0.0)
        .yalign(0.0)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(18)
        .margin_end(18)
        .build();
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&label)
        .build()
}

/// Asks the user, and gives `true` only for "Send".
async fn confirm_send(dialog: &adw::Dialog, letter: &Letter, info: &SendInfo) -> bool {
    let question = adw::AlertDialog::new(
        Some(&format!("Send this email to {}?", letter.broker)),
        Some(&info.question(letter)),
    );
    question.add_responses(&[("cancel", "Cancel"), ("send", "Send")]);
    question.set_response_appearance("send", adw::ResponseAppearance::Suggested);
    question.set_default_response(Some("cancel"));
    question.set_close_response("cancel");
    question.choose_future(Some(dialog)).await == "send"
}

/// Sends the letter. If this gives a text, the letter did not go out.
async fn send(page: &Rc<Page>, letter: Letter) -> Option<String> {
    let broker = letter.broker.clone();
    match page.context.run(move |b| b.send(&letter)).await {
        Ok(Delivery::Sent) => page.context.toast(&format!("Sent to {broker}")),
        Ok(Delivery::NoSuchAddress) => page
            .context
            .toast(&format!("The email address of {broker} does not exist")),
        Err(error) if error.is_disconnected() => page.context.show_error(&error),
        Err(error) => return Some(error.to_string()),
    }
    letters::start_refresh(page);
    None
}

async fn open_mail(button: &gtk::Button, letter: &Letter) {
    // `root` is the window. The system can place the mail app near it.
    let window = button.root().and_downcast::<gtk::Window>();
    let result = gtk::UriLauncher::new(&letter.mail_link())
        .launch_future(window.as_ref())
        .await;
    match result {
        Ok(()) => button.set_label("Copied: paste it in the email"),
        Err(error) => {
            button.set_label("Copied, but no email app opened");
            eprintln!("Cannot open the email app: {error}");
        }
    }
}

async fn mark_sent(page: &Rc<Page>, letter: Letter) {
    match page.context.run(move |b| b.mark_sent(&letter)).await {
        Ok(()) => page.context.toast("Marked as sent"),
        Err(error) => return page.context.show_error(&error),
    }
    letters::start_refresh(page);
}
