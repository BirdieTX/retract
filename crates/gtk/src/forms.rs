//! The "Forms" page: the website forms that the user did not submit yet.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::{Form, Status};

use crate::context::Context;
use crate::{form, letters, sent};

pub struct Page {
    pub context: Context,
    /// Shows one of the children below by its name.
    stack: gtk::Stack,
    find: gtk::Button,
    waiting: adw::PreferencesGroup,
    list: gtk::ListBox,
}

// The names of the children of the stack.
const NO_DETAILS: &str = "no-details";
const NO_BROKERS: &str = "no-brokers";
const FORMS: &str = "forms";

pub fn page(context: &Context) -> gtk::Stack {
    let page = Rc::new(Page {
        context: context.clone(),
        stack: gtk::Stack::new(),
        find: gtk::Button::builder()
            .label("Find forms")
            .halign(gtk::Align::Center)
            .css_classes(["pill", "suggested-action"])
            .build(),
        waiting: adw::PreferencesGroup::builder()
            .title("Not submitted yet")
            .build(),
        list: sent::list(),
    });

    let stack = &page.stack;
    stack.add_named(&gtk::Box::default(), Some("start"));
    stack.add_named(
        &letters::message(
            "retract-person-symbolic",
            "Enter your details first",
            "A form needs your name, your email address, and the place where you live.",
        ),
        Some(NO_DETAILS),
    );
    stack.add_named(
        &letters::message(
            "retract-search-symbolic",
            "Download the broker list first",
            "You can do this on the Brokers page.",
        ),
        Some(NO_BROKERS),
    );
    stack.add_named(&forms_view(&page), Some(FORMS));

    // Read the forms each time that the page becomes visible.
    stack.connect_map(glib::clone!(
        #[strong]
        page,
        move |_| start_refresh(&page)
    ));
    page.stack.clone()
}

fn forms_view(page: &Rc<Page>) -> adw::PreferencesPage {
    page.find.connect_clicked(glib::clone!(
        #[weak]
        page,
        move |_| {
            glib::spawn_future_local(async move { page.find_forms().await });
        }
    ));

    let new = adw::PreferencesGroup::builder()
        .title("Website forms")
        .description(
            "Some brokers take requests only on their website. Retract finds these brokers \
             and writes the text for you. You open each form and submit it yourself.",
        )
        .build();
    new.add(&page.find);
    page.waiting.add(&page.list);

    let view = adw::PreferencesPage::new();
    view.add(&new);
    view.add(&page.waiting);
    view
}

pub fn start_refresh(page: &Rc<Page>) {
    let page = Rc::clone(page);
    glib::spawn_future_local(async move { page.refresh().await });
}

impl Page {
    async fn find_forms(self: Rc<Self>) {
        self.find.set_sensitive(false);
        let result = self.context.run(|b| b.find_forms()).await;
        self.find.set_sensitive(true);
        match result {
            Ok(0) => self.context.toast("There are no more forms"),
            Ok(1) => self.context.toast("1 new form"),
            Ok(count) => self.context.toast(&format!("{count} new forms")),
            Err(error) => return self.context.show_error(&error),
        }
        self.refresh().await;
    }

    async fn refresh(self: Rc<Self>) {
        let result = self.context.run(|b| Ok((b.status()?, b.forms()?))).await;
        match result {
            Ok((status, forms)) => self.show(&status, forms),
            Err(error) => self.context.show_error(&error),
        }
    }

    fn show(self: &Rc<Self>, status: &Status, forms: Vec<Form>) {
        self.stack.set_visible_child_name(if !status.is_set_up() {
            NO_DETAILS
        } else if status.brokers_known == 0 {
            NO_BROKERS
        } else {
            FORMS
        });

        self.waiting.set_visible(!forms.is_empty());
        self.waiting.set_description(Some(&match forms.len() {
            1 => "1 form".to_string(),
            count => format!("{count} forms"),
        }));
        self.list.remove_all();
        for form in forms {
            self.list.append(&self.row(form));
        }
    }

    fn row(self: &Rc<Self>, form: Form) -> adw::ActionRow {
        let row = sent::plain_row(&form.broker, form.website());
        row.add_suffix(&gtk::Image::from_icon_name("retract-next-symbolic"));
        row.set_activatable(true);
        row.connect_activated(glib::clone!(
            #[weak(rename_to = page)]
            self,
            move |row| form::present(row, &page, &form)
        ));
        row
    }
}
