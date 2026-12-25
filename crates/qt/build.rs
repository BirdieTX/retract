//! Cargo runs this before it compiles the app. It makes the C++ code that
//! connects Rust to Qt, and puts the QML files and the icons into the program.

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("io.github.birdietx.Retract").qml_files([
        "qml/Main.qml",
        "qml/DetailsPage.qml",
        "qml/BrokersPage.qml",
        "qml/EmailsPage.qml",
        "qml/FormsPage.qml",
        "qml/SentPage.qml",
        "qml/EmailDialog.qml",
        "qml/FormDialog.qml",
        "qml/RequestDialog.qml",
        "qml/MailDialog.qml",
        "qml/AboutDialog.qml",
        "qml/Icon.qml",
        "qml/ListRow.qml",
        "qml/Hint.qml",
    ]))
    .qt_module("Quick")
    .qt_module("QuickControls2")
    .qrc("icons.qrc")
    .files(["src/controller.rs"])
    .build();
}
