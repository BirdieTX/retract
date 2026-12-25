//! The `Controller` QML object. The pages read its properties and call its
//! functions. It does the same work as `Context` in the GTK frontend.

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use retract_core::{
    Backend, Delivery, Details, Error, FoundReply, Letter, MailInfo, Result, bundle, notice,
};
use serde_json::{Value, json};

use crate::view;

/// The macro reads this module and makes a C++ class from it. In QML, the names
/// change from `write_letters` to `writeLetters`.
#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        // "starting", "error" or "ready". The window shows one view for each.
        #[qproperty(QString, phase)]
        #[qproperty(QString, error_text)]
        #[qproperty(bool, is_set_up)]
        #[qproperty(bool, has_brokers)]
        #[qproperty(bool, downloading)]
        // True while a job runs that must not start a second time.
        #[qproperty(bool, busy)]
        // The lists are JSON text. See view.rs.
        #[qproperty(QString, places)]
        #[qproperty(QString, details)]
        #[qproperty(QString, brokers)]
        #[qproperty(QString, letters)]
        #[qproperty(QString, forms)]
        #[qproperty(QString, sent)]
        #[qproperty(QString, removed)]
        #[qproperty(QString, complaints)]
        #[qproperty(QString, replies)]
        #[qproperty(QString, mail)]
        #[qproperty(QString, backend_version)]
        #[qproperty(QString, backend_license)]
        #[qproperty(QString, issues)]
        type Controller = super::ControllerRust;

        /// Starts Python and reads the first data. Also for "Try again".
        /// The title and the text of the message about the early test version, or
        /// `null`.
        #[qinvokable]
        fn notice(&self) -> QString;

        #[qinvokable]
        fn notice_closed(&self);

        #[qinvokable]
        fn start(self: Pin<&mut Self>);

        #[qinvokable]
        fn save_details(
            self: Pin<&mut Self>,
            name: &QString,
            email: &QString,
            place: &QString,
            city: &QString,
            region: &QString,
            country: &QString,
        );

        #[qinvokable]
        fn download_brokers(self: Pin<&mut Self>);

        #[qinvokable]
        fn find_brokers(self: Pin<&mut Self>, text: &QString);

        /// These need the full name of the broker.
        #[qinvokable]
        fn write_letter(self: Pin<&mut Self>, broker: &QString);

        #[qinvokable]
        fn write_form(self: Pin<&mut Self>, broker: &QString);

        #[qinvokable]
        fn skip_broker(self: Pin<&mut Self>, broker: &QString);

        #[qinvokable]
        fn stop_skipping(self: Pin<&mut Self>, broker: &QString);

        #[qinvokable]
        fn write_letters(self: Pin<&mut Self>, limit: i32);

        #[qinvokable]
        fn find_forms(self: Pin<&mut Self>);

        /// The user submitted this form.
        #[qinvokable]
        fn mark_submitted(self: Pin<&mut Self>, reference: &QString);

        /// The form wants an identity document. The answer is `id_refused`.
        #[qinvokable]
        fn refuse_id(self: Pin<&mut Self>, reference: &QString);

        #[qsignal]
        fn id_refused(self: Pin<&mut Self>, text: QString);

        /// Reads the letters, the forms and the requests again.
        #[qinvokable]
        fn refresh(self: Pin<&mut Self>);

        /// Reads what the user must know about a letter. The answer is
        /// `letter_opened`.
        #[qinvokable]
        fn open_letter(self: Pin<&mut Self>, mark: &QString);

        /// Sends a letter to the broker. The answer is `letter_sent`.
        #[qinvokable]
        fn send_letter(self: Pin<&mut Self>, mark: &QString);

        /// `info` is JSON text. See `view::letter`.
        #[qsignal]
        fn letter_opened(self: Pin<&mut Self>, info: QString);

        /// `error` is empty if the letter is sent.
        #[qsignal]
        fn letter_sent(self: Pin<&mut Self>, error: QString);

        #[qinvokable]
        fn mark_sent(self: Pin<&mut Self>, mark: &QString);

        #[qinvokable]
        fn undo_sent(self: Pin<&mut Self>, reference: &QString, is_form: bool);

        #[qinvokable]
        fn remove_request(self: Pin<&mut Self>, reference: &QString);

        #[qinvokable]
        fn restore_request(self: Pin<&mut Self>, reference: &QString);

        #[qinvokable]
        fn delete_removed(self: Pin<&mut Self>, reference: &QString);

        #[qinvokable]
        fn read_reply(self: Pin<&mut Self>, reference: &QString, text: &QString);

        #[qinvokable]
        fn check_late(self: Pin<&mut Self>);

        /// Reads the replies from the mailbox.
        #[qinvokable]
        fn check_replies(self: Pin<&mut Self>);

        /// Fills `mail` for the "Email account" dialog. The answer is
        /// `mail_loaded`.
        #[qinvokable]
        fn load_mail(self: Pin<&mut Self>);

        #[qinvokable]
        fn connect_mail(self: Pin<&mut Self>, password: &QString, smtp: &QString, imap: &QString);

        #[qinvokable]
        fn disconnect_mail(self: Pin<&mut Self>);

        /// The user saved a new email address, and can connect its account.
        #[qsignal]
        fn account_offered(self: Pin<&mut Self>);

        #[qsignal]
        fn mail_loaded(self: Pin<&mut Self>);

        /// The result of `connect_mail`. `error` is empty if it worked.
        #[qsignal]
        fn mail_connected(self: Pin<&mut Self>, error: QString);

        /// A short message. If `removed` is not empty, the message has an
        /// "Undo" button that restores this request.
        #[qsignal]
        fn message(self: Pin<&mut Self>, text: QString, removed: QString);

        /// The tool read the reply. `ok` is false if it refused the text.
        #[qsignal]
        fn reply_read(self: Pin<&mut Self>, ok: bool, text: QString);
    }

    impl cxx_qt::Threading for Controller {}
}

use qobject::Controller;

pub struct ControllerRust {
    phase: QString,
    error_text: QString,
    is_set_up: bool,
    has_brokers: bool,
    downloading: bool,
    busy: bool,
    places: QString,
    details: QString,
    brokers: QString,
    letters: QString,
    forms: QString,
    sent: QString,
    removed: QString,
    complaints: QString,
    replies: QString,
    mail: QString,
    backend_version: QString,
    backend_license: QString,
    issues: QString,
    // The fields below are not properties, so QML does not see them.
    /// `Arc` lets more than one thread own the back end, and `Mutex` lets only
    /// one of them use it at a time. It is `None` until Python runs.
    backend: Arc<Mutex<Option<Backend>>>,
    /// The details with the fields that the form does not show.
    saved: Details,
    /// The number and the text of the last search. See `find_brokers`.
    last_search: u32,
    search_text: String,
}

impl Default for ControllerRust {
    fn default() -> Self {
        let empty = QString::from("[]");
        Self {
            phase: QString::from("starting"),
            error_text: QString::default(),
            is_set_up: false,
            has_brokers: false,
            downloading: false,
            busy: false,
            places: text(&view::places()),
            details: QString::from("{}"),
            brokers: QString::from(r#"{"count":"","rows":[]}"#),
            letters: empty.clone(),
            forms: empty.clone(),
            sent: empty.clone(),
            removed: empty.clone(),
            complaints: empty.clone(),
            replies: empty,
            mail: QString::from("{}"),
            backend_version: QString::from(bundle::version()),
            backend_license: QString::from(&bundle::license()),
            issues: QString::from(notice::ISSUES),
            backend: Arc::default(),
            saved: Details::default(),
            last_search: 0,
            search_text: String::new(),
        }
    }
}

fn text(value: &Value) -> QString {
    QString::from(&value.to_string())
}

/// `Pin<&mut Controller>` is a mutable reference to an object that C++ owns, so
/// Rust must not move it. `as_mut()` lends it to a function for one call.
impl Controller {
    /// Runs `job` on a different thread, then runs `done` with the result.
    ///
    /// Qt draws the window on the main thread. If we wait for Python there, the
    /// window stops. `queue` sends `done` back to the main thread, because only
    /// that thread can change the properties.
    fn run<T, J, D>(self: Pin<&mut Self>, job: J, done: D)
    where
        T: Send + 'static,
        J: FnOnce(&mut Backend) -> Result<T> + Send + 'static,
        D: FnOnce(Pin<&mut Self>, Result<T>) + Send + 'static,
    {
        let backend = Arc::clone(&self.rust().backend);
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let result = match backend.lock().expect("no job panicked before").as_mut() {
                Some(backend) => job(backend),
                None => Err(Error::Stopped),
            };
            // An error here means that the window is closed. That is fine.
            let _ = qt_thread.queue(move |controller| done(controller, result));
        });
    }

    /// The same as `run`, for a change to the data. When the change is done, it
    /// shows a message and reads the lists again.
    fn change<T, J, M>(mut self: Pin<&mut Self>, job: J, message: M)
    where
        T: Send + 'static,
        J: FnOnce(&mut Backend) -> Result<T> + Send + 'static,
        M: FnOnce(T) -> (String, String) + Send + 'static,
    {
        if *self.busy() {
            return;
        }
        self.as_mut().set_busy(true);
        self.run(job, move |mut controller, result| {
            controller.as_mut().set_busy(false);
            match result {
                Ok(value) => {
                    let (text, removed) = message(value);
                    controller
                        .as_mut()
                        .message(QString::from(&text), QString::from(&removed));
                }
                Err(error) => controller.as_mut().show_error(&error),
            }
            controller.refresh();
        });
    }

    /// When Python is gone, the window shows the "Try again" view.
    fn show_error(mut self: Pin<&mut Self>, error: &Error) {
        let text = QString::from(&error.to_string());
        if error.is_disconnected() {
            self.as_mut().set_error_text(text);
            self.set_phase(QString::from("error"));
        } else {
            self.message(text, QString::default());
        }
    }

    pub fn notice(&self) -> QString {
        text(&view::notice())
    }

    pub fn notice_closed(&self) {
        notice::closed();
    }

    pub fn start(mut self: Pin<&mut Self>) {
        self.as_mut().set_phase(QString::from("starting"));
        let backend = Arc::clone(&self.rust().backend);
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let result = open(&backend);
            let _ = qt_thread.queue(move |mut controller| match result {
                Ok(details) => {
                    let details = details.unwrap_or_default();
                    controller
                        .as_mut()
                        .set_details(text(&view::details(&details)));
                    controller.as_mut().rust_mut().saved = details;
                    // Before the first setup there is no account, so ignore the error.
                    controller.as_mut().refresh_mail(|_, _| {});
                    controller.as_mut().refresh();
                    controller.set_phase(QString::from("ready"));
                }
                Err(error) => {
                    controller
                        .as_mut()
                        .set_error_text(QString::from(&error.to_string()));
                    controller.set_phase(QString::from("error"));
                }
            });
        });
    }

    pub fn save_details(
        mut self: Pin<&mut Self>,
        name: &QString,
        email: &QString,
        place: &QString,
        city: &QString,
        region: &QString,
        country: &QString,
    ) {
        if *self.busy() {
            return;
        }
        self.as_mut().set_busy(true);
        let details = Details {
            name: name.to_string(),
            email: email.to_string(),
            place: place.to_string(),
            city: city.to_string(),
            region: region.to_string(),
            country: country.to_string(),
            // Keep the values that the form does not show.
            ..self.rust().saved.clone()
        };
        self.run(
            move |backend| backend.save_details(&details).map(|()| details),
            |mut controller, result| {
                controller.as_mut().set_busy(false);
                match result {
                    Ok(details) => {
                        let is_new = controller.rust().saved.email.trim() != details.email.trim();
                        controller.as_mut().rust_mut().saved = details;
                        controller.as_mut().refresh();
                        controller.refresh_mail(move |controller, info| match info {
                            Ok(info) if is_new && info.can_connect() => {
                                controller.account_offered();
                            }
                            _ => controller.message(
                                QString::from("Your details are saved"),
                                QString::default(),
                            ),
                        });
                    }
                    Err(error) => controller.show_error(&error),
                }
            },
        );
    }

    pub fn download_brokers(mut self: Pin<&mut Self>) {
        if *self.downloading() {
            return;
        }
        self.as_mut().set_downloading(true);
        self.run(
            |backend| backend.download_brokers(),
            |mut controller, result| {
                controller.as_mut().set_downloading(false);
                match result {
                    Ok(download) => {
                        let text = if download.is_offline() {
                            "Cannot reach the registries. This is the built-in list."
                        } else {
                            "The broker list is up to date"
                        };
                        controller
                            .as_mut()
                            .message(QString::from(text), QString::default());
                        controller.refresh();
                    }
                    Err(error) => controller.show_error(&error),
                }
            },
        );
    }

    /// Each search gets a number. If the user types more before the answer
    /// comes, the number is old and we ignore that answer.
    pub fn find_brokers(mut self: Pin<&mut Self>, text_to_find: &QString) {
        let search = text_to_find.to_string();
        let number = {
            let mut rust = self.as_mut().rust_mut();
            rust.last_search = rust.last_search.wrapping_add(1);
            rust.search_text = search.clone();
            rust.last_search
        };
        self.run(
            move |backend| backend.find_brokers(&search),
            move |controller, result| {
                if controller.rust().last_search != number {
                    return;
                }
                match result {
                    Ok(found) => controller.set_brokers(text(&view::brokers(&found))),
                    Err(error) => controller.show_error(&error),
                }
            },
        );
    }

    /// Searches for the text that is in the search box now.
    fn find_again(self: Pin<&mut Self>) {
        let search = QString::from(&self.rust().search_text);
        self.find_brokers(&search);
    }

    pub fn write_letter(self: Pin<&mut Self>, broker: &QString) {
        let broker = broker.to_string();
        let message = format!("The email to {broker} is on the Emails page");
        self.change(
            move |backend| backend.write_letter(&broker),
            |()| (message, String::new()),
        );
    }

    pub fn write_form(self: Pin<&mut Self>, broker: &QString) {
        let broker = broker.to_string();
        let message = format!("The form of {broker} is on the Forms page");
        self.change(
            move |backend| backend.write_form(&broker),
            |()| (message, String::new()),
        );
    }

    pub fn find_forms(self: Pin<&mut Self>) {
        self.change(
            |backend| backend.find_forms(),
            |count| {
                let text = match count {
                    0 => "There are no more forms".to_string(),
                    1 => "1 new form".to_string(),
                    count => format!("{count} new forms"),
                };
                (text, String::new())
            },
        );
    }

    pub fn mark_submitted(self: Pin<&mut Self>, reference: &QString) {
        let reference = reference.to_string();
        self.change(
            move |backend| backend.mark_submitted(&reference),
            |()| ("The request is on the Sent page".into(), String::new()),
        );
    }

    pub fn refuse_id(mut self: Pin<&mut Self>, reference: &QString) {
        if *self.busy() {
            return;
        }
        self.as_mut().set_busy(true);
        let reference = reference.to_string();
        self.run(
            move |backend| backend.refuse_id(&reference),
            |mut controller, result| {
                controller.as_mut().set_busy(false);
                match result {
                    Ok(reply) => {
                        controller.as_mut().id_refused(QString::from(&reply.text()));
                        controller.refresh();
                    }
                    Err(error) => controller.show_error(&error),
                }
            },
        );
    }

    pub fn skip_broker(self: Pin<&mut Self>, broker: &QString) {
        let broker = broker.to_string();
        let message = format!("Retract does not write to {broker}");
        self.change(
            move |backend| backend.skip_broker(&broker),
            |()| (message, String::new()),
        );
    }

    pub fn stop_skipping(self: Pin<&mut Self>, broker: &QString) {
        let broker = broker.to_string();
        let message = format!("Retract can write to {broker} again");
        self.change(
            move |backend| backend.stop_skipping(&broker),
            |()| (message, String::new()),
        );
    }

    pub fn write_letters(self: Pin<&mut Self>, limit: i32) {
        // The box in the window has 1 as its lowest value.
        let limit = u32::try_from(limit).unwrap_or(1);
        self.change(
            move |backend| backend.write_letters(limit),
            |count| {
                let text = match count {
                    0 => "There are no more brokers with an email address".to_string(),
                    1 => "1 new email".to_string(),
                    count => format!("{count} new emails"),
                };
                (text, String::new())
            },
        );
    }

    pub fn refresh(self: Pin<&mut Self>) {
        self.run(
            |backend| {
                Ok((
                    backend.status()?,
                    backend.unsent_letters()?,
                    backend.forms()?,
                    backend.sent_requests()?,
                    backend.removed_requests()?,
                ))
            },
            |mut controller, result| match result {
                Ok((status, letters, forms, sent, removed)) => {
                    let now = now();
                    controller.as_mut().set_is_set_up(status.is_set_up());
                    controller
                        .as_mut()
                        .set_has_brokers(status.brokers_known > 0);
                    controller
                        .as_mut()
                        .set_letters(text(&view::letters(&letters)));
                    controller.as_mut().set_forms(text(&view::forms(&forms)));
                    controller
                        .as_mut()
                        .set_sent(text(&view::requests(&sent, now)));
                    controller
                        .as_mut()
                        .set_removed(text(&view::requests(&removed, now)));
                    // The broker list shows what the user did with each broker.
                    controller.find_again();
                }
                Err(error) => controller.show_error(&error),
            },
        );
    }

    pub fn open_letter(self: Pin<&mut Self>, mark: &QString) {
        let mark = mark.to_string();
        self.run(
            move |backend| {
                let letter = find_letter(backend, &mark)?;
                Ok(view::letter(&letter, &backend.send_info()?))
            },
            |controller, result| match result {
                Ok(info) => controller.letter_opened(text(&info)),
                Err(error) => controller.show_error(&error),
            },
        );
    }

    pub fn send_letter(mut self: Pin<&mut Self>, mark: &QString) {
        if *self.busy() {
            return;
        }
        self.as_mut().set_busy(true);
        let mark = mark.to_string();
        self.run(
            move |backend| {
                let letter = find_letter(backend, &mark)?;
                Ok((backend.send(&letter)?, letter.broker))
            },
            |mut controller, result| {
                controller.as_mut().set_busy(false);
                match result {
                    Ok((delivery, broker)) => {
                        let message = match delivery {
                            Delivery::Sent => format!("Sent to {broker}"),
                            Delivery::NoSuchAddress => {
                                format!("The email address of {broker} does not exist")
                            }
                        };
                        controller.as_mut().letter_sent(QString::default());
                        controller
                            .as_mut()
                            .message(QString::from(&message), QString::default());
                        controller.refresh();
                    }
                    Err(error) if !error.is_disconnected() => {
                        controller.letter_sent(QString::from(&error.to_string()));
                    }
                    Err(error) => controller.show_error(&error),
                }
            },
        );
    }

    pub fn mark_sent(self: Pin<&mut Self>, mark: &QString) {
        let mark = mark.to_string();
        self.change(
            move |backend| {
                let letter = find_letter(backend, &mark)?;
                backend.mark_sent(&letter)
            },
            |()| ("Marked as sent".into(), String::new()),
        );
    }

    pub fn undo_sent(self: Pin<&mut Self>, reference: &QString, is_form: bool) {
        let reference = reference.to_string();
        self.change(
            move |backend| backend.undo_sent(&reference),
            move |()| {
                let text = if is_form {
                    "The form is on the Forms page again"
                } else {
                    "The email is on the Emails page again"
                };
                (text.into(), String::new())
            },
        );
    }

    pub fn remove_request(self: Pin<&mut Self>, reference: &QString) {
        let reference = reference.to_string();
        let removed = reference.clone();
        self.change(
            move |backend| backend.remove_request(&reference),
            move |()| ("The request is removed".into(), removed),
        );
    }

    pub fn restore_request(self: Pin<&mut Self>, reference: &QString) {
        let reference = reference.to_string();
        self.change(
            move |backend| backend.restore_request(&reference),
            |()| ("The request is restored".into(), String::new()),
        );
    }

    pub fn delete_removed(self: Pin<&mut Self>, reference: &QString) {
        let reference = reference.to_string();
        self.change(
            move |backend| backend.delete_removed(&reference),
            |()| ("The request is deleted".into(), String::new()),
        );
    }

    pub fn read_reply(mut self: Pin<&mut Self>, reference: &QString, reply: &QString) {
        if *self.busy() {
            return;
        }
        self.as_mut().set_busy(true);
        let (reference, reply) = (reference.to_string(), reply.to_string());
        self.run(
            move |backend| backend.read_reply(&reference, &reply),
            |mut controller, result| {
                controller.as_mut().set_busy(false);
                match result {
                    Ok(reply) => {
                        let mut text = reply.text();
                        if reply.has_answer() {
                            text.push_str(
                                "\n\nThere is an answer for you to send on the Emails page.",
                            );
                        }
                        controller.as_mut().reply_read(true, QString::from(&text));
                        controller.refresh();
                    }
                    // The user can correct the text, so this is not a message
                    // that goes away.
                    Err(error) if !error.is_disconnected() => {
                        controller.reply_read(false, QString::from(&error.to_string()));
                    }
                    Err(error) => controller.show_error(&error),
                }
            },
        );
    }

    pub fn check_replies(mut self: Pin<&mut Self>) {
        if *self.busy() {
            return;
        }
        self.as_mut().set_busy(true);
        self.run(
            |backend| backend.check_replies(),
            |mut controller, result| {
                controller.as_mut().set_busy(false);
                match result {
                    Ok(found) => {
                        let message = match found.len() {
                            0 => "No new replies".to_string(),
                            1 => "1 new reply".to_string(),
                            count => format!("{count} new replies"),
                        };
                        controller.show_replies(&found, &message);
                    }
                    Err(error) => controller.show_error(&error),
                }
            },
        );
    }

    fn show_replies(mut self: Pin<&mut Self>, found: &[FoundReply], message: &str) {
        self.as_mut()
            .message(QString::from(message), QString::default());
        self.as_mut().set_replies(text(&view::replies(found)));
        self.refresh();
    }

    pub fn load_mail(self: Pin<&mut Self>) {
        self.refresh_mail(|controller, result| match result {
            Ok(_) => controller.mail_loaded(),
            Err(error) => controller.show_error(&error),
        });
    }

    /// Reads the state of the email account, then runs `done`.
    fn refresh_mail<D>(self: Pin<&mut Self>, done: D)
    where
        D: FnOnce(Pin<&mut Self>, Result<MailInfo>) + Send + 'static,
    {
        self.run(
            |backend| backend.mail_info(),
            |mut controller, result| {
                let mail = match &result {
                    Ok(info) => view::mail(info),
                    // The window can show the address without the password manager.
                    Err(_) => json!({ "email": controller.rust().saved.email }),
                };
                controller.as_mut().set_mail(text(&mail));
                done(controller, result);
            },
        );
    }

    pub fn connect_mail(
        mut self: Pin<&mut Self>,
        password: &QString,
        smtp: &QString,
        imap: &QString,
    ) {
        if *self.busy() {
            return;
        }
        self.as_mut().set_busy(true);
        let (password, smtp, imap) = (password.to_string(), smtp.to_string(), imap.to_string());
        self.run(
            move |backend| backend.connect_mail(&password, &smtp, &imap),
            |mut controller, result| {
                controller.as_mut().set_busy(false);
                match result {
                    Ok(found) => {
                        controller.as_mut().mail_connected(QString::default());
                        controller.as_mut().refresh_mail(|_, _| {});
                        let message = match found.len() {
                            0 => "Your email account is connected".to_string(),
                            1 => "Connected. 1 new reply is on the Sent page".to_string(),
                            count => {
                                format!("Connected. {count} new replies are on the Sent page")
                            }
                        };
                        controller.show_replies(&found, &message);
                    }
                    Err(error) if !error.is_disconnected() => {
                        controller.mail_connected(QString::from(&error.to_string()));
                    }
                    Err(error) => controller.show_error(&error),
                }
            },
        );
    }

    pub fn disconnect_mail(mut self: Pin<&mut Self>) {
        self.as_mut().change(
            |backend| backend.disconnect_mail(),
            |()| {
                (
                    "The password is removed from your computer".into(),
                    String::new(),
                )
            },
        );
        // The jobs run one after the other, so this reads the new state.
        self.refresh_mail(|_, _| {});
    }

    pub fn check_late(mut self: Pin<&mut Self>) {
        if *self.busy() {
            return;
        }
        self.as_mut().set_busy(true);
        self.run(
            |backend| backend.check_late(),
            |mut controller, result| {
                controller.as_mut().set_busy(false);
                match result {
                    Ok(check) => {
                        controller
                            .as_mut()
                            .message(QString::from(&check.text()), QString::default());
                        controller
                            .as_mut()
                            .set_complaints(text(&view::complaints(&check.complaints)));
                        controller.refresh();
                    }
                    Err(error) => controller.show_error(&error),
                }
            },
        );
    }
}

/// Starts Python and keeps it in `slot`. This runs on a different thread.
fn open(slot: &Mutex<Option<Backend>>) -> Result<Option<Details>> {
    let mut slot = slot.lock().expect("no job panicked before");
    let backend = slot.insert(Backend::open()?);
    backend.details()
}

/// QML knows a letter only by its mark.
fn find_letter(backend: &Backend, mark: &str) -> Result<Letter> {
    let letters = backend.unsent_letters()?;
    letters
        .into_iter()
        .find(|letter| letter.mark() == mark)
        .ok_or_else(|| Error::Refused("This email is not there now.".into()))
}

/// Seconds since 1970.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}
