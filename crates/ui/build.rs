//! Recompile the translations embedded by rust-i18n when a catalog changes.

fn main() {
    println!("cargo::rerun-if-changed=locales");
}
