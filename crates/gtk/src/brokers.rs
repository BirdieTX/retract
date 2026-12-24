//! The "Brokers" page: download the list and search it.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::{Broker, SearchResult};

use crate::context::Context;

struct Page {
    context: Context,
    /// Shows one of the children below by its name.
    stack: gtk::Stack,
    search: gtk::SearchEntry,
    count: gtk::Label,
    list: gtk::ListBox,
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
        last_search: Cell::new(0),
    });

    page.stack.add_named(&empty_view(&page), Some(EMPTY));
    page.stack.add_named(&downloading_view(), Some(DOWNLOADING));
    page.stack.add_named(&list_view(&page), Some(LIST));

    // GTK sends this signal a moment after the user stops typing.
    page.search.connect_search_changed(glib::clone!(
        #[strong]
        page,
        move |_| start_find(&page)
    ));

    if has_brokers {
        page.stack.set_visible_child_name(LIST);
        start_find(&page);
    }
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
        .icon_name("folder-download-symbolic")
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
        .icon_name("view-refresh-symbolic")
        .tooltip_text("Download the list again")
        .build();
    connect_download(&update, page);

    let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    top.append(&page.search);
    top.append(&update);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.append(&page.count);
    content.append(&page.list);
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&clamp(&content))
        .build();

    let view = gtk::Box::new(gtk::Orientation::Vertical, 0);
    view.append(&clamp(&top));
    view.append(&scroll);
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
    async fn download(&self) {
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
    /// Each search gets a number. If the user types more before the answer
    /// comes, the number is old and we ignore that answer.
    async fn find(&self) {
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

    fn show(&self, found: &SearchResult) {
        self.count.set_label(&count_text(found));
        self.list.set_visible(!found.brokers.is_empty());
        self.list.remove_all();
        for broker in &found.brokers {
            self.list.append(&row(broker));
        }
    }
}

fn row(broker: &Broker) -> adw::ActionRow {
    let contact = if broker.email.is_empty() {
        "No email address in the list"
    } else {
        &broker.email
    };
    let subtitle = if broker.registered {
        format!("{contact}\nOn a government registry")
    } else {
        contact.to_string()
    };
    let row = adw::ActionRow::new();
    // Names such as "Dun & Bradstreet" are not markup. Set this before the
    // title, because GTK reads the title immediately.
    row.set_use_markup(false);
    row.set_title(&broker.name);
    row.set_subtitle(&subtitle);
    row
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
