//! The "Your details" page.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::places::PLACES;
use retract_core::{Details, Error, MailInfo};

use crate::context::Context;
use crate::{mail, sent};

/// The widgets of the form.
struct Form {
    name: adw::EntryRow,
    email: adw::EntryRow,
    place: adw::ComboRow,
    city: adw::EntryRow,
    region: adw::EntryRow,
    country: adw::EntryRow,
    save: gtk::Button,
    /// The details from the back end, with the fields that the form does
    /// not show yet.
    saved: Details,
    /// The email address that was saved last. It is empty before the first time.
    saved_email: RefCell<String>,
}

pub fn page(context: &Context, saved: Details, sent_page: &Rc<sent::Page>) -> adw::PreferencesPage {
    // `Rc` lets each signal below own the same form.
    let form = Rc::new(Form::new(saved));

    let about_you = adw::PreferencesGroup::builder()
        .title("About you")
        .description("Each email contains these details, so that a broker can find you.")
        .build();
    about_you.add(&form.name);
    about_you.add(&form.email);
    about_you.add(&form.place);

    let location = adw::PreferencesGroup::builder()
        .title("Location (optional)")
        .description("If you enter these, each email contains them too.")
        .build();
    location.add(&form.city);
    location.add(&form.region);
    location.add(&form.country);

    let actions = adw::PreferencesGroup::new();
    actions.add(&form.save);

    // "Save" is available only when the required fields have a value.
    for row in [&form.name, &form.email] {
        row.connect_changed(glib::clone!(
            #[weak]
            form,
            move |_| form.update_save()
        ));
    }
    form.place.connect_selected_notify(glib::clone!(
        #[weak]
        form,
        move |_| form.update_save()
    ));
    form.update_save();

    let account = Account::new(sent_page);
    form.save.connect_clicked(glib::clone!(
        #[strong]
        form,
        #[strong]
        context,
        #[strong]
        account,
        move |_| {
            glib::spawn_future_local(glib::clone!(
                #[strong]
                form,
                #[strong]
                context,
                #[strong]
                account,
                async move { save(&form, &context, &account).await }
            ));
        }
    ));

    let page = adw::PreferencesPage::new();
    page.add(&about_you);
    page.add(&location);
    page.add(&actions);
    // The account needs the saved email address, so it comes after "Save".
    page.add(&account.group);
    page.connect_map(move |_| account.start_refresh());
    page
}

/// The section for the email account. It is visible only when there is a saved
/// email address.
struct Account {
    sent_page: Rc<sent::Page>,
    group: adw::PreferencesGroup,
    row: adw::ActionRow,
    button: gtk::Button,
}

impl Account {
    fn new(sent_page: &Rc<sent::Page>) -> Rc<Self> {
        let account = Rc::new(Account {
            sent_page: Rc::clone(sent_page),
            group: adw::PreferencesGroup::builder()
                .title("Sending and replies")
                .description(
                    "Retract can send the emails and read the replies through your own mailbox.",
                )
                .visible(false)
                .build(),
            row: adw::ActionRow::builder().use_markup(false).build(),
            button: gtk::Button::builder().valign(gtk::Align::Center).build(),
        });
        account.row.add_suffix(&account.button);
        account.group.add(&account.row);
        account.button.connect_clicked(glib::clone!(
            #[weak]
            account,
            move |_| account.start_dialog()
        ));
        account
    }

    fn start_dialog(self: &Rc<Self>) {
        let account = Rc::clone(self);
        glib::spawn_future_local(async move {
            account.button.set_sensitive(false);
            // The user can connect or disconnect the account in the dialog.
            let closed = glib::clone!(
                #[weak]
                account,
                move || account.start_refresh()
            );
            mail::present(&account.group, &account.sent_page, closed).await;
            account.button.set_sensitive(true);
        });
    }

    fn start_refresh(self: &Rc<Self>) {
        let account = Rc::clone(self);
        glib::spawn_future_local(async move {
            account.refresh().await;
        });
    }

    /// Shows the state of the account. Gives `None` if there is no saved email
    /// address yet, or if there is a problem with the password manager.
    async fn refresh(&self) -> Option<MailInfo> {
        let context = &self.sent_page.context;
        let result = context
            .run(|b| Ok((b.details()?, b.mail_info())))
            .await
            .unwrap_or((None, Err(Error::NoDataFolder)));
        let (Some(details), info) = result else {
            self.group.set_visible(false);
            return None;
        };
        let info = info.ok();
        let connected = info.as_ref().is_some_and(|info| info.connected);
        self.row.set_title(&details.email);
        self.row.set_subtitle(if connected {
            "Connected"
        } else {
            "Not connected"
        });
        self.button
            .set_label(if connected { "Change…" } else { "Set up…" });
        self.group.set_visible(true);
        info
    }

    /// Asks if the user wants to connect the account now. Call this after the
    /// user saves an email address that is new.
    async fn offer(self: &Rc<Self>) {
        let question = adw::AlertDialog::new(
            Some("Connect your email account?"),
            Some(&format!(
                "Your details are saved. Retract can send your emails and read the replies \
                 through {}. You can also do this later, at the bottom of this page.",
                self.row.title()
            )),
        );
        question.add_responses(&[("later", "Not now"), ("connect", "Set up…")]);
        question.set_response_appearance("connect", adw::ResponseAppearance::Suggested);
        question.set_default_response(Some("connect"));
        question.set_close_response("later");
        if question.choose_future(Some(&self.group)).await == "connect" {
            self.start_dialog();
        }
    }
}

async fn save(form: &Form, context: &Context, account: &Rc<Account>) {
    form.save.set_sensitive(false);
    let details = form.details();
    let email = details.email.trim().to_string();
    let result = context.run(move |b| b.save_details(&details)).await;
    form.update_save();
    if let Err(error) = result {
        return context.show_error(&error);
    }
    let is_new = form.saved_email.replace(email.clone()) != email;
    match account.refresh().await {
        Some(info) if is_new && info.can_connect() => account.offer().await,
        _ => context.toast("Your details are saved"),
    }
}

impl Form {
    fn new(saved: Details) -> Self {
        let names: Vec<&str> = PLACES.iter().map(|(_, name)| *name).collect();
        let place = adw::ComboRow::builder()
            .title("Where you live")
            .subtitle("This selects the law that your emails use")
            .model(&gtk::StringList::new(&names))
            // The search needs to know which text belongs to each item.
            .expression(gtk::PropertyExpression::new(
                gtk::StringObject::static_type(),
                gtk::Expression::NONE,
                "string",
            ))
            .enable_search(true)
            .build();
        let selected = PLACES.iter().position(|(code, _)| *code == saved.place);
        place.set_selected(selected.map_or(gtk::INVALID_LIST_POSITION, |i| i as u32));

        Form {
            name: entry("Full legal name", &saved.name),
            email: entry("Email address", &saved.email),
            place,
            city: entry("City or town", &saved.city),
            region: entry("State, province or county", &saved.region),
            country: entry("Country", &saved.country),
            save: gtk::Button::builder()
                .label("Save")
                .halign(gtk::Align::Center)
                .css_classes(["pill", "suggested-action"])
                .build(),
            saved_email: RefCell::new(saved.email.clone()),
            saved,
        }
    }

    /// The code of the selected place, or `None` when nothing is selected.
    fn place_code(&self) -> Option<&'static str> {
        PLACES
            .get(self.place.selected() as usize)
            .map(|(code, _)| *code)
    }

    fn update_save(&self) {
        let complete = !self.name.text().trim().is_empty()
            && !self.email.text().trim().is_empty()
            && self.place_code().is_some();
        self.save.set_sensitive(complete);
    }

    fn details(&self) -> Details {
        Details {
            name: self.name.text().into(),
            email: self.email.text().into(),
            place: self.place_code().unwrap_or_default().into(),
            city: self.city.text().into(),
            region: self.region.text().into(),
            country: self.country.text().into(),
            // Keep the values that this form does not show.
            ..self.saved.clone()
        }
    }
}

fn entry(title: &str, text: &str) -> adw::EntryRow {
    adw::EntryRow::builder().title(title).text(text).build()
}
