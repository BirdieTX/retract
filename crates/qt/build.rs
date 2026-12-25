//! Cargo runs this before it compiles the app. It makes the C++ code that
//! connects Rust to Qt, and puts the QML files and the icons into the program.

use std::path::{Path, PathBuf};
use std::{env, fs};

use cxx_qt_build::{CxxQtBuilder, QmlModule};

/// The files `data/icons/retract-(name)-symbolic.svg`. The GTK app uses them too.
const ICONS: [&str; 10] = [
    "about", "download", "error", "form", "mail", "next", "person", "refresh", "search", "send",
];

fn main() {
    #[cfg(windows)]
    windows_details();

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
    .qrc(icons())
    .files(["src/controller.rs"])
    .build();
}

/// Puts the icon and the name into the .exe file.
#[cfg(windows)]
fn windows_details() {
    winresource::WindowsResource::new()
        // Qt looks for this name, and uses the icon for the window too.
        .set_icon_with_id("../../data/icons/retract.ico", "IDI_ICON1")
        .set("ProductName", "Retract")
        // The Task Manager shows this text.
        .set("FileDescription", "Retract")
        .compile()
        .expect("the resource compiler of Windows works");
}

/// Makes the list of the icons that go into the program, and gives its path. Qt
/// needs its SVG plugin to show them. On Fedora, this is qt6-qtsvg.
///
/// Each icon is there in a dark and a light version. Qt can also change the
/// color of an icon while the app runs, but the style of KDE ignores that.
fn icons() -> PathBuf {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/icons");
    println!("cargo::rerun-if-changed={}", source.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets this")).join("icons");

    let app_icon = format!("{}/io.github.birdietx.Retract.svg", source.display());
    let mut list = format!("<file alias=\"retract.svg\">{app_icon}</file>\n");
    for (folder, color) in [("dark", "#2e3436"), ("light", "#ffffff")] {
        fs::create_dir_all(out.join(folder)).expect("Cargo made this folder");
        for name in ICONS {
            let path = source.join(format!("retract-{name}-symbolic.svg"));
            let svg = fs::read_to_string(&path).expect("the icon exists");
            assert!(svg.contains("#2e3436"), "{name} has a different color");
            let file = out.join(folder).join(format!("{name}.svg"));
            fs::write(&file, svg.replace("#2e3436", color)).expect("we can write in OUT_DIR");
            list += &format!(
                "<file alias=\"{folder}/{name}.svg\">{}</file>\n",
                file.display()
            );
        }
    }
    let qrc = out.join("icons.qrc");
    // Qt wants "/" in this file, also on Windows.
    let list = list.replace('\\', "/");
    let text = format!("<RCC><qresource prefix=\"/icons\">\n{list}</qresource></RCC>\n");
    fs::write(&qrc, text).expect("we can write in OUT_DIR");
    qrc
}
