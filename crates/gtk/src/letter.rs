//! The dialog that shows one letter.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::Letter;

use crate::letters::{self, Page};

/// Opens the dialog in the window that contains `parent`.
pub fn present(parent: &adw::ActionRow, page: &Rc<Page>, letter: &Letter) {
    let open = gtk::Button::builder()
        .label("Copy and open mail app")
        .css_classes(["suggested-action"])
        .hexpand(true)
        .build();
    let sent = gtk::Button::builder()
        .label("Mark as sent")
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
    buttons.append(&open);
    buttons.append(&sent);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&letter_text(letter)));
    view.add_bottom_bar(&buttons);

    let dialog = adw::Dialog::builder()
        .title(&letter.broker)
        .content_width(560)
        .content_height(620)
        .child(&view)
        .build();

    open.connect_clicked(glib::clone!(
        #[weak]
        page,
        #[strong]
        letter,
        move |button| {
            // The mail app needs the text, so copy it before the app opens.
            button.clipboard().set_text(&letter.body);
            let button = button.clone();
            let letter = letter.clone();
            glib::spawn_future_local(async move { open_mail(&button, &page, letter).await });
        }
    ));
    sent.connect_clicked(glib::clone!(
        #[weak]
        page,
        #[weak]
        dialog,
        #[strong(rename_to = reference)]
        letter.reference,
        move |button| {
            button.set_sensitive(false);
            let reference = reference.clone();
            glib::spawn_future_local(async move {
                mark_sent(&page, reference).await;
                dialog.close();
            });
        }
    ));
    // Without this, the letter gets the focus: GTK selects all the text and
    // scrolls to the end.
    dialog.set_focus(Some(&open));
    dialog.present(Some(parent));
}

fn letter_text(letter: &Letter) -> gtk::ScrolledWindow {
    let text = format!(
        "To: {}\nSubject: {}\n\n{}",
        letter.to, letter.subject, letter.body
    );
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

async fn open_mail(button: &gtk::Button, page: &Page, letter: Letter) {
    let link = match page.context.run(move |b| b.mail_link(&letter)).await {
        Ok(link) => link,
        Err(error) => return page.context.show_error(&error),
    };
    // `root` is the window. The system can place the mail app near it.
    let window = button.root().and_downcast::<gtk::Window>();
    let result = gtk::UriLauncher::new(&link)
        .launch_future(window.as_ref())
        .await;
    match result {
        Ok(()) => button.set_label("Copied: paste it in the mail"),
        Err(error) => {
            button.set_label("Copied, but no mail app opened");
            eprintln!("Cannot open the mail app: {error}");
        }
    }
}

async fn mark_sent(page: &Rc<Page>, reference: String) {
    match page.context.run(move |b| b.mark_sent(&reference)).await {
        Ok(()) => page.context.toast("Marked as sent"),
        Err(error) => return page.context.show_error(&error),
    }
    letters::start_refresh(page);
}
