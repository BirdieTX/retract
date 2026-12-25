//! The "Emails" page: write emails and list the ones that are not sent.
//!
//! The user sees "email", but the code says "letter", because the Python tool
//! uses that word. We show the text of the tool without a change.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::{Letter, Status};

use crate::context::Context;
use crate::letter;

pub struct Page {
    pub context: Context,
    /// Shows one of the children below by its name.
    stack: gtk::Stack,
    limit: adw::SpinRow,
    write: gtk::Button,
    waiting: adw::PreferencesGroup,
    list: gtk::ListBox,
}

// The names of the children of the stack.
const NO_DETAILS: &str = "no-details";
const NO_BROKERS: &str = "no-brokers";
const LETTERS: &str = "letters";

pub fn page(context: &Context) -> gtk::Stack {
    let page = Rc::new(Page {
        context: context.clone(),
        stack: gtk::Stack::new(),
        // From 1 to 100 in steps of 1.
        limit: adw::SpinRow::with_range(1.0, 100.0, 1.0),
        write: gtk::Button::builder()
            .label("Write emails")
            .halign(gtk::Align::Center)
            .css_classes(["pill", "suggested-action"])
            .build(),
        waiting: adw::PreferencesGroup::builder()
            .title("Not sent yet")
            .build(),
        list: gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .build(),
    });

    let stack = &page.stack;
    stack.add_named(&gtk::Box::default(), Some("start"));
    stack.add_named(
        &message(
            "retract-person-symbolic",
            "Enter your details first",
            "An email needs your name, your email address, and the place where you live.",
        ),
        Some(NO_DETAILS),
    );
    stack.add_named(
        &message(
            "retract-search-symbolic",
            "Download the broker list first",
            "You can do this on the Brokers page.",
        ),
        Some(NO_BROKERS),
    );
    stack.add_named(&letters_view(&page), Some(LETTERS));

    // "Map" means that the page becomes visible. The details or the broker
    // list can be different from the last time, so read everything again.
    stack.connect_map(glib::clone!(
        #[strong]
        page,
        move |_| start_refresh(&page)
    ));
    page.stack.clone()
}

pub fn message(icon: &str, title: &str, text: &str) -> adw::StatusPage {
    adw::StatusPage::builder()
        .icon_name(icon)
        .title(title)
        .description(text)
        .build()
}

fn letters_view(page: &Rc<Page>) -> adw::PreferencesPage {
    page.limit.set_title("Number of emails");
    page.limit.set_value(20.0);
    page.write.connect_clicked(glib::clone!(
        #[weak]
        page,
        move |_| {
            glib::spawn_future_local(async move { page.write().await });
        }
    ));

    let new = adw::PreferencesGroup::builder()
        .title("New emails")
        .description(
            "Retract writes to the next brokers on the list. It does not send them yet. \
             Some companies possibly do not have your data yet, and an email gives them \
             your name and email address.",
        )
        .build();
    new.add(&page.limit);
    let action = adw::PreferencesGroup::new();
    action.add(&page.write);
    page.waiting.add(&page.list);

    let view = adw::PreferencesPage::new();
    view.add(&new);
    view.add(&action);
    view.add(&page.waiting);
    view
}

pub fn start_refresh(page: &Rc<Page>) {
    let page = Rc::clone(page);
    glib::spawn_future_local(async move { page.refresh().await });
}

impl Page {
    async fn write(self: Rc<Self>) {
        let limit = self.limit.value() as u32;
        self.write.set_sensitive(false);
        let result = self.context.run(move |b| b.write_letters(limit)).await;
        self.write.set_sensitive(true);
        match result {
            Ok(0) => self
                .context
                .toast("There are no more brokers with an email address"),
            Ok(1) => self.context.toast("1 new email"),
            Ok(count) => self.context.toast(&format!("{count} new emails")),
            Err(error) => return self.context.show_error(&error),
        }
        self.refresh().await;
    }

    async fn refresh(self: Rc<Self>) {
        let result = self
            .context
            .run(|b| Ok((b.status()?, b.unsent_letters()?)))
            .await;
        match result {
            Ok((status, letters)) => self.show(&status, letters),
            Err(error) => self.context.show_error(&error),
        }
    }

    fn show(self: &Rc<Self>, status: &Status, letters: Vec<Letter>) {
        self.stack.set_visible_child_name(if !status.is_set_up() {
            NO_DETAILS
        } else if status.brokers_known == 0 {
            NO_BROKERS
        } else {
            LETTERS
        });

        self.waiting.set_visible(!letters.is_empty());
        self.waiting.set_description(Some(&match letters.len() {
            1 => "1 email".to_string(),
            count => format!("{count} emails"),
        }));
        self.list.remove_all();
        for letter in letters {
            self.list.append(&self.row(letter));
        }
    }

    fn row(self: &Rc<Self>, letter: Letter) -> adw::ActionRow {
        let row = adw::ActionRow::new();
        // Names are not markup. Set this before the title.
        row.set_use_markup(false);
        row.set_title(&letter.broker);
        row.set_subtitle(&format!("{} to {}", letter.kind(), letter.to));
        row.add_suffix(&gtk::Image::from_icon_name("retract-next-symbolic"));
        row.set_activatable(true);
        row.connect_activated(glib::clone!(
            #[weak(rename_to = page)]
            self,
            move |row| letter::present(row, &page, &letter)
        ));
        row
    }
}
