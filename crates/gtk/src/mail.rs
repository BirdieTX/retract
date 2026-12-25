//! The "Email account" dialog.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::{MailInfo, Provider};

use crate::sent::{self, Page};

/// Reads the account, then opens the dialog in the window with `parent`.
pub fn present(parent: &gtk::Button, page: &Rc<Page>) {
    let parent = parent.clone();
    let page = Rc::clone(page);
    glib::spawn_future_local(async move {
        parent.set_sensitive(false);
        let info = page.context.run(|b| b.mail_info()).await;
        parent.set_sensitive(true);
        match info {
            Ok(info) => dialog(&page, &info).present(Some(&parent)),
            Err(error) => page.context.show_error(&error),
        }
    });
}

fn dialog(page: &Rc<Page>, info: &MailInfo) -> adw::Dialog {
    let content = adw::PreferencesPage::new();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&content));
    let dialog = adw::Dialog::builder()
        .title("Email account")
        .content_width(460)
        .content_height(500)
        .child(&view)
        .build();

    if info.connected {
        content.add(&connected_group(&dialog, page, info));
    } else if info.provider == Provider::Microsoft {
        content.add(&text_group(&info.email, info.provider.help()));
    } else {
        content.add(&connect_group(&dialog, page, info));
    }
    dialog
}

/// The title of a group is markup, so change "&" and "<" in the text.
fn text_group(title: &str, text: &str) -> adw::PreferencesGroup {
    adw::PreferencesGroup::builder()
        .title(glib::markup_escape_text(title))
        .description(glib::markup_escape_text(text))
        .build()
}

fn connected_group(
    dialog: &adw::Dialog,
    page: &Rc<Page>,
    info: &MailInfo,
) -> adw::PreferencesGroup {
    let remove = gtk::Button::builder()
        .label("Remove the password")
        .halign(gtk::Align::Center)
        .css_classes(["pill"])
        .build();
    remove.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        move |remove| {
            remove.set_sensitive(false);
            glib::spawn_future_local(async move {
                match page.context.run(|b| b.disconnect_mail()).await {
                    Ok(()) => page
                        .context
                        .toast("The password is removed from your computer"),
                    Err(error) => page.context.show_error(&error),
                }
                dialog.close();
            });
        }
    ));
    let group = text_group(
        &info.email,
        "This account is connected. The password is in the password manager of your system.",
    );
    group.add(&remove);
    group
}

fn connect_group(dialog: &adw::Dialog, page: &Rc<Page>, info: &MailInfo) -> adw::PreferencesGroup {
    let needs_servers = info.provider == Provider::Unknown;
    let server = |title: &str| {
        adw::EntryRow::builder()
            .title(title)
            .visible(needs_servers)
            .build()
    };
    let imap = server("IMAP server");
    let smtp = server("SMTP server");
    let password = adw::PasswordEntryRow::builder().title("Password").build();
    // An error stays here, so that the user can read it and correct the data.
    let problem = gtk::Label::builder()
        .wrap(true)
        .margin_top(12)
        .visible(false)
        .css_classes(["error"])
        .build();
    let connect = gtk::Button::builder()
        .label("Connect")
        .halign(gtk::Align::Center)
        .margin_top(12)
        .sensitive(false)
        .css_classes(["pill", "suggested-action"])
        .build();
    let note = gtk::Label::builder()
        .label(
            "Retract keeps the password in the password manager of your system, \
             and gives it only to your mail server.",
        )
        .wrap(true)
        .margin_top(12)
        .css_classes(["dim-label", "caption"])
        .build();

    password.connect_changed(glib::clone!(
        #[weak]
        connect,
        move |password| connect.set_sensitive(!password.text().is_empty())
    ));
    connect.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        page,
        #[weak]
        imap,
        #[weak]
        smtp,
        #[weak]
        password,
        #[weak]
        problem,
        move |connect| {
            let connect = connect.clone();
            let (secret, smtp, imap) = (
                password.text().to_string(),
                smtp.text().to_string(),
                imap.text().to_string(),
            );
            connect.set_sensitive(false);
            connect.set_label("Connecting…");
            problem.set_visible(false);
            glib::spawn_future_local(async move {
                let result = page
                    .context
                    .run(move |b| b.connect_mail(&secret, &smtp, &imap))
                    .await;
                connect.set_label("Connect");
                connect.set_sensitive(true);
                match result {
                    Ok(found) => {
                        dialog.close();
                        page.context.toast(&match found.len() {
                            0 => "Your email account is connected".to_string(),
                            1 => "Connected. 1 new reply is on the Sent page".to_string(),
                            count => {
                                format!("Connected. {count} new replies are on the Sent page")
                            }
                        });
                        page.show_replies(&found);
                        sent::start_refresh(&page);
                    }
                    Err(error) if error.is_disconnected() => {
                        dialog.close();
                        page.context.show_error(&error);
                    }
                    Err(error) => {
                        problem.set_label(&error.to_string());
                        problem.set_visible(true);
                    }
                }
            });
        }
    ));

    let group = text_group(&info.email, info.provider.help());
    group.add(&imap);
    group.add(&smtp);
    group.add(&password);
    group.add(&problem);
    group.add(&connect);
    group.add(&note);
    group
}
