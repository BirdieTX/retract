//! The "Your details" page.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use retract_core::Details;
use retract_core::places::PLACES;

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

    form.save.connect_clicked(glib::clone!(
        #[strong]
        form,
        #[strong]
        context,
        move |_| {
            glib::spawn_future_local(glib::clone!(
                #[strong]
                form,
                #[strong]
                context,
                async move { save(&form, &context).await }
            ));
        }
    ));

    let page = adw::PreferencesPage::new();
    page.add(&about_you);
    page.add(&account_group(sent_page));
    page.add(&location);
    page.add(&actions);
    page
}

/// Opens the "Email account" dialog.
fn account_group(sent_page: &Rc<sent::Page>) -> adw::PreferencesGroup {
    let button = gtk::Button::builder()
        .label("Set up…")
        .valign(gtk::Align::Center)
        .build();
    button.connect_clicked(glib::clone!(
        #[weak]
        sent_page,
        move |button| mail::present(button, &sent_page)
    ));
    let row = adw::ActionRow::builder()
        .title("Email account")
        .subtitle("Gmail or a different provider. Save your details first.")
        .build();
    row.add_suffix(&button);
    let group = adw::PreferencesGroup::builder()
        .title("Sending and replies (optional)")
        .description("Retract can send the emails and read the replies through your own mailbox.")
        .build();
    group.add(&row);
    group
}

async fn save(form: &Form, context: &Context) {
    form.save.set_sensitive(false);
    let details = form.details();
    match context.run(move |b| b.save_details(&details)).await {
        Ok(()) => context.toast("Your details are saved"),
        Err(error) => context.show_error(&error),
    }
    form.update_save();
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
