//! Puts our icons into the program. So they are always there, also on a computer
//! that does not have the GNOME icon theme.

fn main() {
    glib_build_tools::compile_resources(
        &["../../data/icons"],
        "icons.gresource.xml",
        "icons.gresource",
    );
}
