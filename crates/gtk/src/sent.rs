//! The "Sent" page: the sent requests, the late ones, and the removed ones.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::{Complaint, FoundReply, Request};

use crate::context::Context;
use crate::{mail, request};

pub struct Page {
    pub context: Context,
    /// Shows one of the children below by its name.
    stack: gtk::Stack,
    check: gtk::Button,
    check_mail: gtk::Button,
    replies: adw::PreferencesGroup,
    reply_list: gtk::ListBox,
    complaints: adw::PreferencesGroup,
    complaint_list: gtk::ListBox,
    requests: adw::PreferencesGroup,
    request_list: gtk::ListBox,
    removed: adw::PreferencesGroup,
    removed_list: gtk::ListBox,
}

// The names of the children of the stack.
const NOTHING: &str = "nothing";
const REQUESTS: &str = "requests";

pub fn page(context: &Context) -> gtk::Stack {
    let page = Rc::new(Page {
        context: context.clone(),
        stack: gtk::Stack::new(),
        check: gtk::Button::builder()
            .label("Check")
            .valign(gtk::Align::Center)
            .build(),
        check_mail: gtk::Button::builder()
            .label("Check")
            .valign(gtk::Align::Center)
            .build(),
        replies: adw::PreferencesGroup::builder()
            .title("New replies")
            .visible(false)
            .build(),
        reply_list: list(),
        complaints: adw::PreferencesGroup::builder()
            .title("You can complain about these brokers")
            .visible(false)
            .build(),
        complaint_list: list(),
        requests: adw::PreferencesGroup::builder()
            .title("Sent requests")
            .build(),
        request_list: list(),
        removed: adw::PreferencesGroup::builder()
            .title("Removed requests")
            .description("Retract does not write to these brokers. You can restore a request.")
            .build(),
        removed_list: list(),
    });
    page.replies.add(&page.reply_list);
    page.complaints.add(&page.complaint_list);
    page.requests.add(&page.request_list);
    page.removed.add(&page.removed_list);

    page.stack.add_named(&gtk::Box::default(), Some("start"));
    page.stack.add_named(
        &adw::StatusPage::builder()
            .icon_name("mail-send-symbolic")
            .title("No sent requests")
            .description("When you mark an email as sent, it moves to this page.")
            .build(),
        Some(NOTHING),
    );
    page.stack.add_named(&requests_view(&page), Some(REQUESTS));

    // Read the requests each time that the page becomes visible.
    page.stack.connect_map(glib::clone!(
        #[strong]
        page,
        move |_| start_refresh(&page)
    ));
    page.stack.clone()
}

fn list() -> gtk::ListBox {
    gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build()
}

fn requests_view(page: &Rc<Page>) -> adw::PreferencesPage {
    page.check.connect_clicked(glib::clone!(
        #[weak]
        page,
        move |_| {
            glib::spawn_future_local(async move { page.check_late().await });
        }
    ));
    let row = adw::ActionRow::builder()
        .title("Late answers")
        .subtitle("Writes a reminder to each broker that did not answer in time")
        .build();
    row.add_suffix(&page.check);
    let late = adw::PreferencesGroup::new();
    late.add(&row);
    late.add(&mail_row(page));

    let view = adw::PreferencesPage::new();
    view.add(&late);
    view.add(&page.replies);
    view.add(&page.complaints);
    view.add(&page.requests);
    view.add(&page.removed);
    view
}

fn mail_row(page: &Rc<Page>) -> adw::ActionRow {
    page.check_mail.connect_clicked(glib::clone!(
        #[weak]
        page,
        move |_| {
            glib::spawn_future_local(async move { page.check_replies().await });
        }
    ));
    let account = gtk::Button::builder()
        .icon_name("emblem-system-symbolic")
        .tooltip_text("Email account")
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build();
    account.connect_clicked(glib::clone!(
        #[weak]
        page,
        move |button| mail::present(button, &page)
    ));
    let row = adw::ActionRow::builder()
        .title("Replies by email")
        .subtitle("Reads the replies of the brokers from your mailbox")
        .build();
    row.add_suffix(&account);
    row.add_suffix(&page.check_mail);
    row
}

pub fn start_refresh(page: &Rc<Page>) {
    let page = Rc::clone(page);
    glib::spawn_future_local(async move { page.refresh().await });
}

impl Page {
    async fn refresh(self: Rc<Self>) {
        let result = self
            .context
            .run(|b| Ok((b.sent_requests()?, b.removed_requests()?)))
            .await;
        match result {
            Ok((sent, removed)) => self.show(sent, removed),
            Err(error) => self.context.show_error(&error),
        }
    }

    fn show(self: &Rc<Self>, sent: Vec<Request>, removed: Vec<Request>) {
        self.stack
            .set_visible_child_name(if sent.is_empty() && removed.is_empty() {
                NOTHING
            } else {
                REQUESTS
            });
        self.requests.set_description(Some(&match sent.len() {
            1 => "1 request".to_string(),
            count => format!("{count} requests"),
        }));
        self.request_list.set_visible(!sent.is_empty());
        self.request_list.remove_all();
        for request in sent {
            self.request_list.append(&self.row(request, false));
        }
        self.removed.set_visible(!removed.is_empty());
        self.removed_list.remove_all();
        for request in removed {
            self.removed_list.append(&self.row(request, true));
        }
    }

    fn row(self: &Rc<Self>, request: Request, is_removed: bool) -> adw::ActionRow {
        // A removed request has no deadline, so show only its last status.
        let text = if is_removed {
            request.state_text().to_string()
        } else {
            subtitle(&request)
        };
        let row = plain_row(&request.broker, &text);
        row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
        row.set_activatable(true);
        row.connect_activated(glib::clone!(
            #[weak(rename_to = page)]
            self,
            move |row| request::present(row, &page, &request, is_removed)
        ));
        row
    }

    async fn check_late(self: Rc<Self>) {
        self.check.set_sensitive(false);
        let result = self.context.run(|b| b.check_late()).await;
        self.check.set_sensitive(true);
        match result {
            Ok(check) => {
                self.context.toast(&match check.new_reminders() {
                    0 => "No new reminders".to_string(),
                    1 => "1 reminder is on the Emails page".to_string(),
                    count => format!("{count} reminders are on the Emails page"),
                });
                self.show_complaints(&check.complaints);
            }
            Err(error) => return self.context.show_error(&error),
        }
        self.refresh().await;
    }

    async fn check_replies(self: Rc<Self>) {
        self.check_mail.set_sensitive(false);
        let result = self.context.run(|b| b.check_replies()).await;
        self.check_mail.set_sensitive(true);
        match result {
            Ok(found) => self.show_replies(&found),
            Err(error) => return self.context.show_error(&error),
        }
        self.refresh().await;
    }

    pub fn show_replies(&self, found: &[FoundReply]) {
        self.context.toast(&match found.len() {
            0 => "No new replies".to_string(),
            1 => "1 new reply".to_string(),
            count => format!("{count} new replies"),
        });
        self.replies.set_visible(!found.is_empty());
        self.reply_list.remove_all();
        for item in found {
            let mut text = item.reply.text();
            if item.reply.has_answer() {
                text.push_str("\nThere is an answer for you to send on the Emails page.");
            }
            let row = plain_row(&item.broker, &text);
            row.set_subtitle_selectable(true);
            self.reply_list.append(&row);
        }
    }

    fn show_complaints(&self, complaints: &[Complaint]) {
        self.complaints.set_visible(!complaints.is_empty());
        self.complaint_list.remove_all();
        for complaint in complaints {
            let text = format!(
                "The broker {}. You can report it to {}.\n{}",
                complaint.why, complaint.regulator, complaint.how
            );
            let row = plain_row(&complaint.broker, &text);
            row.set_subtitle_selectable(true);
            self.complaint_list.append(&row);
        }
    }
}

/// A row that does not read "&" and "<" as markup.
pub fn plain_row(title: &str, subtitle: &str) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    // Set this before the title, because GTK reads the title immediately.
    row.set_use_markup(false);
    row.set_title(title);
    row.set_subtitle(subtitle);
    row
}

fn subtitle(request: &Request) -> String {
    let now = glib::DateTime::now_utc().map_or(0, |now| now.to_unix());
    let state = request.state_text();
    if request.is_late(now) {
        format!("{state}\nLate since {}", date(request.due_at))
    } else if request.is_waiting() && request.due_at != 0 {
        format!("{state}\nAnswer due {}", date(request.due_at))
    } else {
        state.to_string()
    }
}

/// The date in the format of the user's language.
pub fn date(seconds: i64) -> String {
    glib::DateTime::from_unix_local(seconds)
        .and_then(|time| time.format("%x"))
        .map_or_else(|_| "unknown".to_string(), |text| text.to_string())
}
