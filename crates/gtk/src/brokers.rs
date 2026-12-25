//! The "Brokers" page: download the list, search it, and select brokers.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::{Backend, Broker, Result, SearchResult};

use crate::context::Context;

struct Page {
    context: Context,
    /// Shows one of the children below by its name.
    stack: gtk::Stack,
    search: gtk::SearchEntry,
    count: gtk::Label,
    list: gtk::ListBox,
    scroll: gtk::ScrolledWindow,
    /// The number of the last search. See [`Page::find`].
    last_search: Cell<u32>,
}

// The names of the children of the stack.
const EMPTY: &str = "empty";
const DOWNLOADING: &str = "downloading";
const LIST: &str = "list";

pub fn page(context: &Context, has_brokers: bool) -> gtk::Stack {
    let page = Rc::new(Page {
        context: context.clone(),
        stack: gtk::Stack::new(),
        search: gtk::SearchEntry::builder()
            .placeholder_text("Search by name")
            .hexpand(true)
            .build(),
        count: gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .css_classes(["dim-label"])
            .build(),
        list: gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .build(),
        scroll: gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build(),
        last_search: Cell::new(0),
    });

    page.stack.add_named(&empty_view(&page), Some(EMPTY));
    page.stack.add_named(&downloading_view(), Some(DOWNLOADING));
    page.stack.add_named(&list_view(&page), Some(LIST));

    // GTK sends this signal a moment after the user stops typing.
    page.search.connect_search_changed(glib::clone!(
        #[strong]
        page,
        move |_| {
            page.scroll.vadjustment().set_value(0.0);
            start_find(&page);
        }
    ));

    if has_brokers {
        page.stack.set_visible_child_name(LIST);
    }
    // The user can send or remove an email on a different page. So read the list
    // again each time that this page becomes visible.
    page.stack.connect_map(glib::clone!(
        #[strong]
        page,
        move |_| {
            if page.stack.visible_child_name().as_deref() == Some(LIST) {
                start_find(&page);
            }
        }
    ));
    page.stack.clone()
}

fn empty_view(page: &Rc<Page>) -> adw::StatusPage {
    let button = gtk::Button::builder()
        .label("Download the list")
        .halign(gtk::Align::Center)
        .css_classes(["pill", "suggested-action"])
        .build();
    connect_download(&button, page);
    adw::StatusPage::builder()
        .icon_name("retract-download-symbolic")
        .title("No broker list")
        .description("The list comes from public registries. Retract sends none of your details.")
        .child(&button)
        .build()
}

fn downloading_view() -> adw::StatusPage {
    let spinner = gtk::Spinner::builder()
        .spinning(true)
        .width_request(32)
        .height_request(32)
        .build();
    adw::StatusPage::builder()
        .title("Downloading the list…")
        .description("This can take a minute.")
        .child(&spinner)
        .build()
}

fn list_view(page: &Rc<Page>) -> gtk::Box {
    let update = gtk::Button::builder()
        .icon_name("retract-refresh-symbolic")
        .tooltip_text("Download the list again")
        .build();
    connect_download(&update, page);

    let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    top.append(&page.search);
    top.append(&update);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.append(&page.count);
    content.append(&page.list);
    page.scroll.set_child(Some(&clamp(&content)));

    let view = gtk::Box::new(gtk::Orientation::Vertical, 0);
    view.append(&clamp(&top));
    view.append(&page.scroll);
    view
}

/// Limits the width, so that lines are not too long in a wide window.
fn clamp(child: &impl IsA<gtk::Widget>) -> adw::Clamp {
    adw::Clamp::builder()
        .child(child)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build()
}

fn connect_download(button: &gtk::Button, page: &Rc<Page>) {
    button.connect_clicked(glib::clone!(
        #[weak]
        page,
        move |_| {
            glib::spawn_future_local(async move { page.download().await });
        }
    ));
}

fn start_find(page: &Rc<Page>) {
    let page = Rc::clone(page);
    glib::spawn_future_local(async move { page.find().await });
}

impl Page {
    async fn download(self: &Rc<Self>) {
        let before = self.stack.visible_child_name();
        self.stack.set_visible_child_name(DOWNLOADING);

        match self.context.run(|b| b.download_brokers()).await {
            Ok(download) => {
                self.find().await;
                self.stack.set_visible_child_name(LIST);
                self.context.toast(if download.is_offline() {
                    "Cannot reach the registries. This is the built-in list."
                } else {
                    "The broker list is up to date"
                });
            }
            Err(error) => {
                if let Some(name) = before {
                    self.stack.set_visible_child_name(&name);
                }
                self.context.show_error(&error);
            }
        }
    }

    /// Searches for the text in the search box.
    ///
    /// Each search gets a number. If the user types more before the answer
    /// comes, the number is old and we ignore that answer.
    async fn find(self: &Rc<Self>) {
        let number = self.last_search.get().wrapping_add(1);
        self.last_search.set(number);

        let text = self.search.text().to_string();
        let result = self.context.run(move |b| b.find_brokers(&text)).await;
        if number != self.last_search.get() {
            return;
        }
        match result {
            Ok(found) => self.show(&found),
            Err(error) => self.context.show_error(&error),
        }
    }

    fn show(self: &Rc<Self>, found: &SearchResult) {
        let position = self.scroll.vadjustment().value();
        self.count.set_label(&count_text(found));
        self.list.set_visible(!found.brokers.is_empty());
        self.list.remove_all();
        for broker in &found.brokers {
            self.list.append(&self.row(broker));
        }
        // The new rows have no size yet, so go back to the old position later.
        glib::idle_add_local_once(glib::clone!(
            #[weak(rename_to = page)]
            self,
            move || page.scroll.vadjustment().set_value(position)
        ));
    }

    fn row(self: &Rc<Self>, broker: &Broker) -> adw::ActionRow {
        let row = adw::ActionRow::new();
        // Names such as "Dun & Bradstreet" are not markup. Set this before the
        // title, because GTK reads the title immediately.
        row.set_use_markup(false);
        row.set_title(&broker.name);
        row.set_subtitle(&broker.text());

        let standing = broker.standing();
        if standing.can_write() {
            let button = self.row_button("Write email", &broker.name, |b, name| {
                b.write_letter(name)?;
                Ok(format!("The email to {name} is on the Emails page"))
            });
            row.add_suffix(&button);
        }
        if standing.can_write_form() {
            let button = self.row_button("Prepare form", &broker.name, |b, name| {
                b.write_form(name)?;
                Ok(format!("The form of {name} is on the Forms page"))
            });
            row.add_suffix(&button);
        }
        if standing.can_skip() {
            let button = self.row_button("Skip", &broker.name, |b, name| {
                b.skip_broker(name)?;
                Ok(format!("Retract does not write to {name}"))
            });
            row.add_suffix(&button);
        }
        if standing.can_stop_skipping() {
            let button = self.row_button("Stop skipping", &broker.name, |b, name| {
                b.stop_skipping(name)?;
                Ok(format!("Retract can write to {name} again"))
            });
            row.add_suffix(&button);
        }
        row
    }

    /// A button that runs `job` for one broker, shows its text, and reads the
    /// list again.
    fn row_button(
        self: &Rc<Self>,
        label: &str,
        broker: &str,
        job: fn(&mut Backend, &str) -> Result<String>,
    ) -> gtk::Button {
        let button = gtk::Button::builder()
            .label(label)
            .valign(gtk::Align::Center)
            .build();
        let broker = broker.to_string();
        button.connect_clicked(glib::clone!(
            #[weak(rename_to = page)]
            self,
            move |button| {
                button.set_sensitive(false);
                let (button, broker) = (button.clone(), broker.clone());
                glib::spawn_future_local(async move {
                    match page.context.run(move |b| job(b, &broker)).await {
                        Ok(text) => page.context.toast(&text),
                        Err(error) => page.context.show_error(&error),
                    }
                    button.set_sensitive(true);
                    page.find().await;
                });
            }
        ));
        button
    }
}

fn count_text(found: &SearchResult) -> String {
    let shown = found.brokers.len();
    match found.matching {
        0 => "No broker has this text in its name.".to_string(),
        1 => "1 broker".to_string(),
        all if all > shown => {
            format!("The first {shown} of {all} brokers. Type a name to find others.")
        }
        all => format!("{all} brokers"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(matching: usize, shown: usize) -> SearchResult {
        let broker = Broker {
            name: "Example".into(),
            email: String::new(),
            website: String::new(),
            registered: false,
            status: String::new(),
            removed: false,
            elsewhere: false,
        };
        SearchResult {
            matching,
            brokers: vec![broker; shown],
        }
    }

    #[test]
    fn says_when_the_list_is_not_complete() {
        assert!(count_text(&found(812, 50)).starts_with("The first 50 of 812"));
        assert_eq!(count_text(&found(50, 50)), "50 brokers");
        assert_eq!(count_text(&found(1, 1)), "1 broker");
    }
}
