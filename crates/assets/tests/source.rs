#![cfg(feature = "embed")]

use gpui::AssetSource;
use treen_assets::assets;

#[test]
fn directories_load_files_by_relative_key_and_list_sorted_prefixes() {
    let files = assets!("tests/fixtures");
    assert_eq!(files.list("").unwrap(), ["message.txt", "zh/message.txt"]);
    assert_eq!(files.list("zh/").unwrap(), ["zh/message.txt"]);
    assert!(files.list("missing/").unwrap().is_empty());
    for (name, expected) in [
        ("message.txt", include_str!("fixtures/message.txt")),
        ("zh/message.txt", include_str!("fixtures/zh/message.txt")),
    ] {
        let bytes = files.load(name).unwrap().unwrap();
        assert_eq!(bytes, expected.as_bytes());
        #[cfg(not(debug_assertions))]
        assert!(matches!(bytes, std::borrow::Cow::Borrowed(_)));
    }
}

#[test]
fn a_second_directory_has_its_own_root() {
    let all = assets!("tests/fixtures");
    let localized = assets!("tests/fixtures/zh/");
    assert_eq!(localized.list("").unwrap(), ["message.txt"]);
    assert_eq!(
        localized.load("message.txt").unwrap(),
        all.load("zh/message.txt").unwrap()
    );
    assert_ne!(localized.load("message.txt").unwrap(), all.load("message.txt").unwrap());
}

#[test]
fn unknown_and_noncanonical_paths_are_missing() {
    let files = assets!("tests/fixtures");
    for key in [
        "",
        "missing.txt",
        "zh/",
        "/message.txt",
        "./message.txt",
        "../source.rs",
        "zh/../message.txt",
        "zh//message.txt",
        r"zh\message.txt",
        "C:/message.txt",
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/message.txt"),
    ] {
        assert!(files.load(key).unwrap().is_none(), "{key:?}");
    }
}
