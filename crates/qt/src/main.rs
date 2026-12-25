//! The Qt frontend of Retract, for KDE Plasma and Windows.
//!
//! * `controller` is the object that connects the QML files to `retract-core`.
//! * `view` changes the data from `retract-core` to JSON for QML.
//! * The `qml` folder contains the window and its pages.

// Without this, Windows opens a black window next to ours. A debug build keeps
// it, because it shows error messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod controller;
mod view;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQuickStyle, QString, QUrl};

fn main() {
    let mut app = QGuiApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut()
            .set_application_name(&QString::from("retract-qt"));
        app.as_mut()
            .set_application_display_name(&QString::from("Retract"));
        app.as_mut()
            .set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
    }
    // Lets the desktop match the window to the .desktop file (icon, name).
    QGuiApplication::set_desktop_file_name(&QString::from(&format!("{}.Qt", retract_core::APP_ID)));
    // KDE Plasma sets its own style. Other Linux desktops get Fusion.
    if cfg!(not(windows)) {
        QQuickStyle::set_fallback_style(&QString::from("Fusion"));
    }

    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(
            "qrc:/qt/qml/io/github/birdietx/Retract/qml/Main.qml",
        ));
    }
    if let Some(app) = app.as_mut() {
        std::process::exit(app.exec());
    }
}
