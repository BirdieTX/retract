//! Puts our own icons into the program. GTK itself contains only some icons, and
//! a computer without the GNOME icon theme does not have the others.

fn main() {
    glib_build_tools::compile_resources(
        &["../../data/icons"],
        "icons.gresource.xml",
        "icons.gresource",
    );
}
