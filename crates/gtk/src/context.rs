//! What each page needs: the back end, and a way to show messages.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use adw::prelude::*;
use gtk::{gio, glib};
use retract_core::{Backend, Error, Result};

use crate::window;

/// A clone of this is cheap. All clones use the same back end.
///
/// The widgets are weak references: they do not keep the window alive after
/// the user closes it.
#[derive(Clone)]
pub struct Context {
    /// `Arc` lets more than one thread own the back end. `Mutex` lets only one
    /// of them use it at a time.
    backend: Arc<Mutex<Backend>>,
    window: glib::WeakRef<adw::ApplicationWindow>,
    toasts: glib::WeakRef<adw::ToastOverlay>,
    /// `RefCell` lets us change the value through a shared reference.
    last_toast: Rc<RefCell<Option<adw::Toast>>>,
}

impl Context {
    pub fn new(
        backend: Backend,
        window: &adw::ApplicationWindow,
        toasts: &adw::ToastOverlay,
    ) -> Self {
        Context {
            backend: Arc::new(Mutex::new(backend)),
            window: window.downgrade(),
            toasts: toasts.downgrade(),
            last_toast: Rc::default(),
        }
    }

    /// Runs `job` on a different thread and waits for its result.
    ///
    /// GTK draws the window on the main thread. If we wait for Python there,
    /// the window stops. `.await` lets GTK continue until the job is done.
    pub async fn run<T, F>(&self, job: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Backend) -> Result<T> + Send + 'static,
    {
        let backend = Arc::clone(&self.backend);
        gio::spawn_blocking(move || {
            let mut backend = backend.lock().expect("no job panicked before");
            job(&mut backend)
        })
        .await
        .expect("the job does not panic")
    }

    /// Shows a short message at the bottom of the window.
    pub fn toast(&self, text: &str) {
        self.show_toast(adw::Toast::new(""), text);
    }

    /// Shows a message with a button. `action` runs when the user clicks it.
    pub fn toast_with_button(&self, text: &str, button: &str, action: impl Fn() + 'static) {
        let toast = adw::Toast::builder().button_label(button).build();
        toast.connect_button_clicked(move |_| action());
        // Give the user more time than the usual 5 seconds.
        toast.set_timeout(10);
        self.show_toast(toast, text);
    }

    fn show_toast(&self, toast: adw::Toast, text: &str) {
        if let Some(toasts) = self.toasts.upgrade() {
            // Without this, GTK reads "&" and "<" in the text as markup.
            toast.set_use_markup(false);
            toast.set_title(text);
            // Close the last message, or the new one waits until it is gone.
            if let Some(last) = self.last_toast.replace(Some(toast.clone())) {
                last.dismiss();
            }
            toasts.add_toast(toast);
        }
    }

    /// Shows an error. When Python is gone, the window shows the page with
    /// the "Try again" button.
    pub fn show_error(&self, error: &Error) {
        match self.window.upgrade() {
            Some(window) if error.is_disconnected() => window::show_error(&window, error),
            _ => self.toast(&error.to_string()),
        }
    }
}
