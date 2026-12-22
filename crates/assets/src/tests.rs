use std::sync::Arc;

use gpui::SvgRenderer;

use super::{IconName, IconNamed, LUCIDE_LICENSE};

#[test]
fn catalog_is_sorted_and_names_round_trip() {
    assert!(IconName::ALL.windows(2).all(|pair| pair[0].path() < pair[1].path()));
    for &icon in IconName::ALL {
        assert_eq!(IconName::from_path(icon.path()), Some(icon));
        assert_eq!(IconNamed::path(icon).as_str(), icon.path());
        assert_eq!(icon.embedded(), Some(icon));
    }
    assert_eq!(IconName::from_path("check.svg"), None);
    assert_eq!(IconName::from_path("icons/missing.svg"), None);
    assert_eq!(IconName::Save.name(), "Save");
    assert_eq!(format!("{:?}", IconName::Save), "Save");
    assert_eq!(IconName::Save.path(), "icons/save.svg");
}

#[test]
fn all_named_icons_render_visible_pixels() {
    let renderer = SvgRenderer::new(Arc::new(()));
    for &icon in IconName::ALL {
        let parsed = renderer
            .parse_svg(icon.svg())
            .unwrap_or_else(|err| panic!("{icon:?}: {err}"));
        let image = renderer.render_parsed(&parsed, 1.).unwrap();
        assert!(
            image
                .as_bytes(0)
                .unwrap()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 0),
            "{icon:?}"
        );
    }
}

#[test]
fn table_and_window_controls_keep_their_specialized_artwork() {
    let up = std::str::from_utf8(IconName::SortAscending.svg()).unwrap();
    let down = std::str::from_utf8(IconName::SortDescending.svg()).unwrap();
    assert_ne!(up, down);
    for svg in [up, down] {
        assert_eq!(svg.matches(r#"opacity="0.2""#).count(), 1);
        assert!(svg.contains(r#"stroke-width="1.6""#));
    }
    for name in [
        IconName::WindowClose,
        IconName::WindowMaximize,
        IconName::WindowMinimize,
        IconName::WindowRestore,
    ] {
        let svg = std::str::from_utf8(name.svg()).unwrap();
        assert!(svg.contains(r#"viewBox="0 0 14 14""#));
        assert!(svg.contains(r#"stroke-width="1""#));
    }
}

#[test]
fn aliases_have_distinct_paths_but_share_the_same_artwork_and_atlas_key() {
    for (alias, current) in [
        (IconName::Building2, IconName::BuildingComplex),
        (IconName::CircleAlert, IconName::CircleExclamationPoint),
        (IconName::CloudAlert, IconName::CloudExclamationPoint),
        (IconName::MessageSquareWarning, IconName::MessageSquareExclamationPoint),
        (IconName::TriangleAlert, IconName::TriangleExclamationPoint),
    ] {
        assert_ne!(alias, current);
        assert_ne!(alias.path(), current.path());
        assert_eq!(alias.svg(), current.svg());
        assert_eq!(alias.cache_key(), current.cache_key());
    }
}

#[test]
fn lucide_and_feather_notices_are_available_to_hosts() {
    assert!(LUCIDE_LICENSE.contains("Lucide Icons and Contributors"));
    assert!(LUCIDE_LICENSE.contains("Cole Bemis"));
}
