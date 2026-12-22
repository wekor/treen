//! Generate the built-in icon catalog from the bundled SVG files.

#![warn(missing_docs)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::{env, fs};

// Keep the public paths that predate these Lucide renames.
const ALIASES: &[(&str, &str)] = &[
    ("building-2", "building-complex"),
    ("circle-alert", "circle-exclamation-point"),
    ("cloud-alert", "cloud-exclamation-point"),
    ("message-square-warning", "message-square-exclamation-point"),
    ("triangle-alert", "triangle-exclamation-point"),
];

fn variant(stem: &str) -> String {
    let mut name = String::new();
    for word in stem.split('-') {
        assert!(
            !word.is_empty() && word.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
            "invalid icon name: {stem}"
        );
        name.push(word.as_bytes()[0].to_ascii_uppercase() as char);
        name.push_str(&word[1..]);
    }
    assert!(
        name.starts_with(|c: char| c.is_ascii_uppercase()) && name != "Self",
        "invalid icon name: {stem}"
    );
    name
}

fn main() {
    println!("cargo::rerun-if-changed=icons");

    // Sort by the full filename, including the extension, for binary search by asset path.
    let mut files = BTreeMap::new();
    for file in fs::read_dir("icons").unwrap() {
        let file = file.unwrap();
        let name = file.file_name().into_string().unwrap();
        if name.ends_with(".svg") && file.file_type().unwrap().is_file() {
            files.insert(name.clone(), name);
        }
    }
    for (alias, target) in ALIASES {
        let file = files
            .get(&format!("{target}.svg"))
            .unwrap_or_else(|| panic!("missing alias target: {target}"));
        let previous = files.insert(format!("{alias}.svg"), file.clone());
        assert!(previous.is_none(), "alias would shadow a file: {alias}");
    }

    let mut generated = String::from("icons! {\n");
    let mut variants = BTreeSet::new();
    for (name, file) in files {
        let ident = variant(name.strip_suffix(".svg").unwrap());
        assert!(variants.insert(ident.clone()), "duplicate IconName::{ident}");
        writeln!(generated, "    {ident} => ({name:?}, {file:?}),").unwrap();
    }
    generated.push_str("}\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("icons.rs"),
        generated,
    )
    .unwrap();
}
