use super::{ColorName, StatusColor, ThemeAppearance, ThemeConfig};
use gpui::{Hsla, px};

/// A color written as a number: `0x` and six or eight hex digits (`0xrrggbb`, `0xrrggbbaa`); other hex (a flag,
/// a mask) is shorter or split with `_`.
fn has_color(line: &str) -> bool {
    line.match_indices("0x").any(|(at, _)| {
        let digits = line[at + 2..].chars().take_while(char::is_ascii_hexdigit).count();
        let after = line[at + 2 + digits..].chars().next();
        (digits == 6 || digits == 8) && after.is_none_or(|c| !c.is_ascii_alphanumeric() || c == 'u')
    })
}

/// Color constructors belong to the fixed palette.
fn builds_color(line: &str) -> bool {
    ["hsla(", "rgba(", "rgb("].iter().any(|f| {
        line.match_indices(f).any(|(at, _)| {
            line[..at]
                .chars()
                .last()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
        })
    })
}

/// Only the fixed palette contains literal colors. Views read typed theme colors and use the shared type scale.
#[test]
fn nothing_outside_the_theme() {
    // Cover the program and every library in the workspace.
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = vec![];
    let mut dirs = Vec::new();
    for group in ["crates", "examples"] {
        for entry in std::fs::read_dir(workspace.join(group)).expect("workspace directory is readable") {
            let path = entry.expect("workspace member is readable").path();
            if path.join("Cargo.toml").is_file() {
                dirs.push(path.join("src"));
            }
        }
    }
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("src is readable").flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") || path.ends_with("theme/src/tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a source file is readable");
            let fixed_palette = path.ends_with("theme/src/palette.rs");
            for (n, line) in text.lines().enumerate() {
                // a size written as a number (`px(12.)`, `px(if … )`); one passed in (`px(size)`) is the caller's
                let raw_size = line
                    .match_indices("text_size(px(")
                    .any(|(at, _)| line[at + 13..].starts_with(|c: char| c.is_ascii_digit() || c == 'i'));
                let bold = line.contains("FontWeight::BOLD") || line.contains("FontWeight::EXTRA_BOLD");
                if raw_size || bold || (!fixed_palette && (has_color(line) || builds_color(line))) {
                    found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                }
            }
        }
    }
    assert!(found.is_empty(), "outside the theme:\n{}", found.join("\n"));
}

fn luminance(color: Hsla) -> f32 {
    fn linear(c: f32) -> f32 {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    let c = color.to_rgb();
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

fn contrast(ink: Hsla, surface: Hsla) -> f32 {
    let (a, b) = (luminance(ink), luminance(surface));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

// The presets use shadcn/ui Neutral with the Blue chart palette.
#[test]
fn built_in_preset_colors_and_metrics() {
    let day = ThemeConfig::default().resolve().unwrap();
    let night = ThemeConfig::for_mode(ThemeAppearance::Dark).resolve().unwrap();
    macro_rules! check {
        ($field:ident, $light:expr, $dark:expr) => {
            assert_eq!(
                day.$field,
                gpui::rgb($light).into(),
                "light {}",
                stringify!($field)
            );
            assert_eq!(
                night.$field,
                gpui::rgb($dark).into(),
                "dark {}",
                stringify!($field)
            );
        };
    }

    check!(background, 0xffffff, 0x0a0a0a);
    check!(foreground, 0x0a0a0a, 0xfafafa);
    check!(card, 0xffffff, 0x171717);
    check!(card_foreground, 0x0a0a0a, 0xfafafa);
    check!(popover, 0xffffff, 0x171717);
    check!(popover_foreground, 0x0a0a0a, 0xfafafa);
    check!(primary, 0x171717, 0xe5e5e5);
    check!(primary_foreground, 0xfafafa, 0x171717);
    check!(secondary, 0xf5f5f5, 0x262626);
    check!(secondary_foreground, 0x171717, 0xfafafa);
    check!(muted, 0xf5f5f5, 0x262626);
    check!(muted_foreground, 0x737373, 0xa1a1a1);
    check!(accent, 0xf5f5f5, 0x262626);
    check!(accent_foreground, 0x171717, 0xfafafa);
    check!(destructive, 0xe7000b, 0xff6467);
    check!(destructive_foreground, 0xffffff, 0x000000);
    check!(ring, 0xa1a1a1, 0x737373);
    check!(sidebar, 0xfafafa, 0x171717);
    check!(sidebar_foreground, 0x0a0a0a, 0xfafafa);
    check!(sidebar_primary, 0x171717, 0x1447e6);
    check!(sidebar_primary_foreground, 0xfafafa, 0xfafafa);
    check!(sidebar_accent, 0xf5f5f5, 0x262626);
    check!(sidebar_accent_foreground, 0x171717, 0xfafafa);
    check!(sidebar_ring, 0xa1a1a1, 0x737373);
    assert_eq!(day.border, gpui::rgb(0xe5e5e5).into());
    assert_eq!(day.input, day.border);
    assert_eq!(night.border, gpui::rgba(0xffffff1a).into());
    assert_eq!(night.input, gpui::rgba(0xffffff26).into());
    for theme in [day, night] {
        assert!(theme.text_selection.a > 0. && theme.text_selection.a < 1.);
        for surface in [theme.background, theme.card, theme.popover] {
            let selected = surface.blend(theme.text_selection);
            assert!(contrast(theme.foreground, selected) >= 4.5);
            assert!(contrast(surface, selected) >= 1.3);
        }
        assert_eq!(
            [
                theme.chart_1,
                theme.chart_2,
                theme.chart_3,
                theme.chart_4,
                theme.chart_5
            ],
            [300, 500, 600, 700, 800].map(|shade| ColorName::Blue.scale(shade))
        );
        let s = theme.space();
        assert_eq!(
            [s.s2, s.s4, s.s6, s.s8, s.s10, s.s12, s.s16, s.s20, s.s24, s.s32],
            [2., 4., 6., 8., 10., 12., 16., 20., 24., 32.].map(px)
        );
        let r = theme.radius();
        assert_eq!(
            [r.r6, r.r8, r.r10, r.r14, r.r18, r.r22, r.r26],
            [6., 8., 10., 14., 18., 22., 26.].map(px)
        );
        let i = theme.icon();
        assert_eq!(
            [i.i12, i.i14, i.i16, i.i20, i.i24].map(|side| side.to_pixels(px(16.))),
            [12., 14., 16., 20., 24.].map(px)
        );
        assert_eq!(theme.status(StatusColor::Destructive).text, theme.destructive);
        assert_eq!(theme.sidebar_border, theme.border);
    }
}

#[test]
fn builtin_names_and_arbitrary_names_share_one_colors_object() {
    let mut config = ThemeConfig::from_json(
        r##"{
        "colors": {
            "primary": "#6d28d9",
            "primary-foreground": "#fff1f2",
            "ball.run": "#12ab3480",
            "brand": "#013245",
            "Brand": "#2468ac",
            "自定义": "#abcdef",
            "primary.background": "#000000",
            "primray": "#003366"
        }
    }"##,
    )
    .unwrap();
    config.mode = ThemeAppearance::Dark;
    let t = config.resolve().unwrap();
    assert_eq!(t.primary, gpui::rgb(0x6d28d9).into());
    assert_eq!(t.color("primary"), Some(t.primary));
    assert_eq!(t.color("primary-foreground"), Some(t.primary_foreground));
    assert_eq!(t.color("sidebar-primary"), Some(t.primary));
    assert_eq!(t.color("ball.run"), Some(gpui::rgba(0x12ab3480).into()));
    assert_eq!(t.color("brand"), Some(gpui::rgb(0x013245).into()));
    assert_eq!(t.color("Brand"), Some(gpui::rgb(0x2468ac).into()));
    assert_eq!(t.color("自定义"), Some(gpui::rgb(0xabcdef).into()));
    assert_eq!(t.color("primary.background"), Some(Hsla::black()));
    assert_eq!(t.color("primray"), Some(gpui::rgb(0x003366).into()));
    assert_eq!(t.color("ball"), None);
    assert_eq!(t.color("ball.run "), None);
    let copied = ThemeConfig {
        colors: (*t).clone().into(),
        ..ThemeConfig::default()
    }
    .resolve()
    .unwrap();
    assert_eq!(copied.color("ball.run"), t.color("ball.run"));
    assert_eq!(copied.color("primary"), Some(t.primary));
    assert_eq!(t.color("primary_foreground"), None);
}

#[test]
fn color_names_have_no_reserved_prefix_or_normalization() {
    let names = [
        "",
        "app.run",
        " Run ",
        "run",
        "colors",
        "status.ready",
        "foo/bar",
        "--warning",
    ];
    let mut config = ThemeConfig::default();
    let mut colors = serde_json::Map::new();
    for name in names {
        colors.insert(name.into(), "#123456".into());
        config.colors.insert(name, gpui::rgb(0x123456).into());
    }
    let json = serde_json::json!({ "colors": colors });
    let parsed = ThemeConfig::from_json(&json.to_string()).unwrap().resolve().unwrap();
    let edited = config.resolve().unwrap();
    assert_eq!(*parsed, *edited);
    for name in names {
        assert_eq!(parsed.color(name), Some(gpui::rgb(0x123456).into()));
    }
    assert_eq!(parsed.color("Run"), None);
    assert_eq!(parsed.color("warning"), Some(ThemeConfig::default().colors.warning));
}

#[test]
fn named_edits_in_rust_override_json_and_survive_rebasing() {
    let mut config = ThemeConfig::from_json(r##"{"colors":{"ball.run":"#000000","success":"#abcdef"}}"##).unwrap();
    let run = config.colors.info;
    config.colors.warning = Hsla::black();
    config.colors.insert("ball.run", run);
    assert_eq!(config.colors.color("ball.run"), Some(run));
    config.colors.insert("success", run);
    config.colors.insert("primary", config.colors.primary);
    config.mode = ThemeAppearance::Dark;
    let t = config.resolve().unwrap();
    assert_eq!(t.color("ball.run"), Some(run));
    assert_eq!(t.color("success"), Some(run));
    assert_eq!(t.warning, Hsla::black());
    assert_eq!(t.warning_foreground, Hsla::white());
    assert_eq!(t.status(StatusColor::Success).fill, run);
    assert_eq!(t.primary, ThemeConfig::default().colors.primary);
    assert_eq!(
        t.background,
        ThemeConfig::for_mode(ThemeAppearance::Dark).colors.background
    );
    assert_eq!(ThemeConfig::default().resolve().unwrap().color("ball.run"), None);
}

#[test]
fn both_presets_expose_only_the_same_39_builtin_colors() {
    for file in [include_str!("../default.json"), include_str!("../dark.json")] {
        let document: serde_json::Value = serde_json::from_str(file).unwrap();
        let colors = document["colors"].as_object().unwrap();
        let t = ThemeConfig::from_json(file).unwrap().resolve().unwrap();
        assert_eq!(colors.len(), 39);
        for (name, value) in colors {
            assert_eq!(
                t.color(name),
                Some(serde_json::from_value(value.clone()).unwrap()),
                "{name}"
            );
        }
        assert_eq!(t.color("brand"), None);
        assert_eq!(t.color("danger"), None);
    }
}

#[test]
fn explicit_status_foregrounds_are_preserved_and_omitted_ones_follow_the_fill() {
    for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        for (role, name) in [
            (StatusColor::Destructive, "destructive"),
            (StatusColor::Success, "success"),
            (StatusColor::Warning, "warning"),
            (StatusColor::Info, "info"),
        ] {
            let mut config = ThemeConfig::from_json(&format!(
                r##"{{"colors":{{"{name}":"#9f1239","{name}-foreground":"#fff1f2"}}}}"##
            ))
            .unwrap();
            config.mode = mode;
            let theme = config.resolve().unwrap();
            assert_eq!(theme.status(role).fill, gpui::rgb(0x9f1239).into());
            assert_eq!(theme.status(role).foreground, gpui::rgb(0xfff1f2).into());
            for (fill, foreground) in [(Hsla::white(), Hsla::black()), (Hsla::black(), Hsla::white())] {
                let mut config = ThemeConfig::for_mode(mode);
                config.colors.insert(name, fill);
                let theme = config.resolve().unwrap();
                let style = theme.status(role);
                assert_eq!(style.foreground, foreground);
                assert_ne!(style.hover, fill);
                assert_ne!(style.active, style.hover);
                assert!(contrast(style.text, theme.background.blend(style.soft)) >= 4.5);
            }
        }
    }
}

#[test]
fn all_status_tints_follow_the_same_rule_for_presets_and_overrides() {
    for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        let mut config = ThemeConfig::for_mode(mode);
        let preset = config.clone().resolve().unwrap();
        config.colors.warning = preset.primary;
        config.colors.success = preset.info;
        config.colors.info = preset.warning;
        config.colors.destructive = preset.success;
        let custom = config.resolve().unwrap();
        let (rest, hover) = match mode {
            ThemeAppearance::Light => (0.1, 0.2),
            ThemeAppearance::Dark => (0.2, 0.3),
        };
        for theme in [&preset, &custom] {
            for (role, fill) in [
                (StatusColor::Success, theme.success),
                (StatusColor::Warning, theme.warning),
                (StatusColor::Info, theme.info),
                (StatusColor::Destructive, theme.destructive),
            ] {
                let style = theme.status(role);
                assert_eq!(style.soft, fill.opacity(rest));
                assert_eq!(style.soft_hover, fill.opacity(hover));
                if role != StatusColor::Destructive {
                    assert!(contrast(style.text, theme.background.blend(style.soft)) >= 4.5);
                    assert!(contrast(style.text, theme.background.blend(style.soft_hover)) >= 4.5);
                }
            }
        }
    }
}

#[test]
fn presets_keep_ordinary_controls_neutral() {
    for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        let t = ThemeConfig::for_mode(mode).resolve().unwrap();
        for color in [
            t.foreground,
            t.background,
            t.card,
            t.popover,
            t.border,
            t.input,
            t.ring,
            t.muted,
            t.muted_foreground,
            t.primary,
            t.primary_foreground,
            t.accent,
            t.secondary,
            t.sidebar,
            t.sidebar_accent,
            t.strong_border(),
            t.secondary_hover(),
        ] {
            assert_eq!(color.s, 0., "{mode:?} has a non-neutral color {color:?}");
        }
        assert_eq!(t.sidebar_accent, t.accent);
        assert_eq!(t.sidebar_accent_foreground, t.accent_foreground);
        assert_eq!(t.card, t.popover);
        assert_eq!(t.card != t.background, t.is_dark());
    }
}

#[test]
fn preset_pairs_recompute_when_hosts_change_the_base() {
    let mut config = ThemeConfig::for_mode(ThemeAppearance::Dark);
    config.colors.background = config.colors.muted;
    config.colors.primary = Hsla::black();
    config.colors.ring = config.colors.info;
    config.colors.accent = Hsla::white();
    let t = config.resolve().unwrap();
    assert_eq!(t.card, t.background);
    assert_eq!(t.popover, t.background);
    assert_eq!(t.primary_foreground, Hsla::white());
    assert_eq!(t.sidebar_primary_foreground, t.primary_foreground);
    assert_eq!(t.sidebar_accent, t.accent);
    assert_eq!(t.sidebar_accent_foreground, t.accent_foreground);
    assert_eq!(t.sidebar_ring, t.info);

    let t = ThemeConfig::from_json(
        r##"{"colors":{"primary":"#ffffff","primary-foreground":"#171717","sidebar-accent":"#16a34a"}}"##,
    )
    .unwrap()
    .resolve()
    .unwrap();
    assert_eq!(t.primary_foreground, gpui::rgb(0x171717).into());
    assert_ne!(t.sidebar_accent, t.accent);
}

#[test]
fn sidebar_hover_ink_accounts_for_the_surface_and_respects_explicit_colors() {
    let config = ThemeConfig::from_json(
        r##"{"colors":{
        "sidebar-accent":"#303033", "sidebar-accent-foreground":"#ffffff",
        "sidebar-hover":"#e4e4e7"
    }}"##,
    )
    .unwrap();
    let theme = config.clone().resolve().unwrap();
    assert_eq!(theme.color("sidebar-hover-foreground"), Some(Hsla::black()));
    assert_eq!(theme.sidebar_accent_foreground, Hsla::white());

    let mut translucent = config;
    translucent.colors.insert("sidebar-hover", Hsla::white().opacity(0.1));
    for (mode, expected) in [
        (ThemeAppearance::Light, Hsla::black()),
        (ThemeAppearance::Dark, Hsla::white()),
    ] {
        translucent.mode = mode;
        let theme = translucent.clone().resolve().unwrap();
        let fill = theme.sidebar.blend(theme.color("sidebar-hover").unwrap());
        let ink = theme.color("sidebar-hover-foreground").unwrap();
        assert_eq!(ink, expected);
        assert!(contrast(ink, fill) >= 4.5);
    }

    let explicit = ThemeConfig::from_json(
        r##"{"colors":{
        "sidebar-hover":"#e4e4e7", "sidebar-hover-foreground":"#18181b"
    }}"##,
    )
    .unwrap()
    .resolve()
    .unwrap();
    assert_eq!(
        explicit.color("sidebar-hover-foreground"),
        Some(gpui::rgb(0x18181b).into())
    );
}

#[test]
fn default_small_text_is_legible_on_its_surfaces() {
    for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        let theme = ThemeConfig::for_mode(mode).resolve().unwrap();
        let t = &theme;
        let check = |name, ink, background| {
            let ratio = contrast(ink, background);
            assert!(ratio >= 4.5, "{mode:?} {name} contrast is {ratio:.2}");
        };
        for surface in [t.background, t.card] {
            check("muted text", t.muted_foreground, surface);
        }
        check("body", t.foreground, t.background);
        check("sidebar", t.sidebar_foreground, t.sidebar);
        check("navigation accent", t.sidebar_accent_foreground, t.sidebar_accent);
        let destructive = t.status(StatusColor::Destructive);
        check(
            "destructive message",
            t.card.blend(destructive.text.opacity(0.9)),
            t.card,
        );
        check("destructive menu item", destructive.text, t.popover);
        check(
            "info message",
            t.card.blend(t.status(StatusColor::Info).text.opacity(0.9)),
            t.card,
        );
        for (name, role) in [
            ("success", StatusColor::Success),
            ("warning", StatusColor::Warning),
            ("info", StatusColor::Info),
        ] {
            let style = t.status(role);
            check(name, style.text, t.card);
            check(name, style.text, t.popover);
            for surface in [t.background, t.card, t.muted] {
                check(name, style.text, surface.blend(style.soft));
                check(name, style.text, surface.blend(style.soft_hover));
            }
        }
        for surface in [t.background, t.card] {
            for state in [t.primary, t.primary.opacity(0.8)] {
                check("primary", t.primary_foreground, surface.blend(state));
            }
            for state in [t.secondary, t.secondary_hover()] {
                check("secondary", t.secondary_foreground, surface.blend(state));
            }
            for role in [
                StatusColor::Success,
                StatusColor::Warning,
                StatusColor::Destructive,
                StatusColor::Info,
            ] {
                let style = t.status(role);
                for state in [style.fill, style.hover, style.active] {
                    check("solid status", style.foreground, surface.blend(state));
                }
            }
        }
        for color in [
            ColorName::Gray,
            ColorName::Red,
            ColorName::Orange,
            ColorName::Amber,
            ColorName::Green,
            ColorName::Cyan,
            ColorName::Sky,
            ColorName::Blue,
            ColorName::Violet,
            ColorName::Pink,
        ] {
            let ratio = contrast(theme.badge_foreground(color), theme.tint_background(color));
            assert!(ratio >= 4.5, "{color:?} badge has contrast {ratio}");
        }
    }
}

// These Neutral pairs fall below 4.5 in some states. Track the reference colors and
// their actual contrast separately so a theme change cannot silently reduce either.
#[test]
fn neutral_muted_and_destructive_contrast_matches_the_reference() {
    for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        let t = ThemeConfig::for_mode(mode).resolve().unwrap();
        let (muted, page, card, selected_row) = if t.is_dark() {
            (5.857, [5.309, 4.367], [4.638, 3.837], 3.900)
        } else {
            (4.349, [3.992, 3.317], [3.992, 3.317], 3.673)
        };
        let check = |ink, surface, reference: f32| {
            let actual = contrast(ink, surface);
            assert!(
                (actual - reference).abs() < 0.001,
                "{mode:?}: expected {reference}, got {actual}"
            );
        };
        check(t.muted_foreground, t.muted, muted);
        let style = t.status(StatusColor::Destructive);
        for (surface, [rest, hover]) in [(t.background, page), (t.card, card)] {
            check(style.text, surface.blend(style.soft), rest);
            check(style.text, surface.blend(style.soft_hover), hover);
        }
        check(style.text, t.muted.blend(style.soft), selected_row);
    }
}

#[test]
fn spacing_steps_inherit_and_override_independently() {
    let steps = |json| {
        let s = ThemeConfig::from_json(json).unwrap().resolve().unwrap().space();
        [s.s6, s.s10, s.s20]
    };
    assert_eq!(
        steps(r#"{"tokens":{"spacing":{"s2":3,"s4":5,"s8":9,"s16":18}}}"#),
        [6., 10., 20.].map(px)
    );
    assert_eq!(
        steps(r#"{"mode":"dark","tokens":{"spacing":{"s6":5.5,"s10":9,"s20":22}}}"#),
        [5.5, 9., 22.].map(px)
    );
}

#[test]
fn radius_steps_inherit_and_override_independently() {
    let steps = |json| {
        let r = ThemeConfig::from_json(json).unwrap().resolve().unwrap().radius();
        [r.r6, r.r8, r.r10, r.r14, r.r18, r.r22, r.r26]
    };
    assert_eq!(
        steps(r#"{"tokens":{"radius":{"r6":4,"r8":6,"r10":8,"r14":12}}}"#),
        [4., 6., 8., 12., 18., 22., 26.].map(px)
    );
    assert_eq!(
        steps(r#"{"tokens":{"radius":{"r18":16.5,"r22":20,"r26":24}}}"#),
        [6., 8., 10., 14., 16.5, 20., 24.].map(px)
    );
}

#[test]
fn icon_overrides_use_the_default_rem_as_their_base() {
    let mut config =
        ThemeConfig::from_json(r#"{"mode":"dark","tokens":{"font":{"size":18},"icon":{"i16":18,"i20":21.5}}}"#)
            .unwrap();
    config.tokens.icon.i12 = px(10.);
    let theme = config.resolve().unwrap();
    let icon = theme.icon();
    assert_eq!(
        [icon.i12, icon.i14, icon.i16, icon.i20, icon.i24].map(|side| side.to_pixels(px(16.))),
        [10., 14., 18., 21.5, 24.].map(px)
    );
    assert_eq!(icon.i16.to_pixels(theme.font().size), px(20.25));
    assert_eq!(theme.space().s16, px(16.));
}

#[test]
fn icon_sizes_reject_unknown_steps_and_invalid_lengths() {
    assert!(ThemeConfig::from_json(r#"{"tokens":{"icon":{"i18":18}}}"#).is_err());
    for key in ["i12", "i14", "i16", "i20", "i24"] {
        let json = serde_json::json!({"tokens":{"icon":{(key):0}}});
        let config: ThemeConfig = serde_json::from_value(json).unwrap();
        assert!(config.resolve().unwrap_err().to_string().contains(key));
    }
    for value in [-1., f32::NAN, f32::INFINITY] {
        let mut config = ThemeConfig::default();
        config.tokens.icon.i16 = px(value);
        assert!(config.resolve().is_err());
    }
}

#[test]
fn spacing_and_radius_share_inclusive_limits_and_reject_nonfinite_lengths() {
    for value in [0., 128., -1., 129., f32::NAN, f32::INFINITY] {
        let valid = (0.0..=128.0).contains(&value);
        let mut spacing = ThemeConfig::default();
        spacing.tokens.spacing.s32 = px(value);
        assert_eq!(spacing.resolve().is_ok(), valid);
        let mut radius = ThemeConfig::default();
        radius.tokens.radius.r6 = px(value);
        assert_eq!(radius.resolve().is_ok(), valid);
    }
    let defaults: serde_json::Value = serde_json::from_str(include_str!("../default.json")).unwrap();
    for scale in ["spacing", "radius"] {
        for key in defaults["tokens"][scale].as_object().unwrap().keys() {
            let json = serde_json::json!({"tokens": { (scale): { (key): 129 }}});
            let config: ThemeConfig = serde_json::from_value(json).unwrap();
            assert!(config.resolve().is_err(), "{scale}.{key}");
        }
    }
}

#[test]
fn validation_reports_the_first_invalid_group_before_resolving_system_fonts() {
    let mut config = ThemeConfig::default();
    config.tokens.metrics.focus_ring_width = px(0.);
    config.tokens.control.md.height = px(5.);
    config.tokens.font.family = "".into();
    assert!(
        config
            .clone()
            .resolve()
            .unwrap_err()
            .to_string()
            .contains("metrics.focus_ring_width")
    );
    config.tokens.metrics.focus_ring_width = px(1.);
    assert!(config.clone().resolve().unwrap_err().to_string().contains("control.md"));
    config.tokens.control.md.height = px(32.);
    assert!(
        config
            .clone()
            .resolve()
            .unwrap_err()
            .to_string()
            .contains("font family")
    );
    config.tokens.font.family = "system".into();
    let theme = config.resolve().unwrap();
    assert_eq!(theme.font().family.as_ref(), ".SystemUIFont");
    assert_ne!(theme.font().mono.as_ref(), "system");
}

#[test]
fn invalid_metrics_never_reach_controls() {
    let mut cfg = ThemeConfig::default();
    cfg.tokens.font.size = px(500.);
    assert!(cfg.resolve().is_err());
}

#[test]
fn disabled_opacity_inherits_and_rejects_invalid_overrides() {
    let old = ThemeConfig::from_json(r#"{"mode":"dark","tokens":{}}"#).unwrap();
    assert_eq!(old.tokens.disabled_opacity, 0.5);
    let custom = ThemeConfig::from_json(r#"{"tokens":{"disabled_opacity":0.65}}"#).unwrap();
    assert_eq!(custom.resolve().unwrap().tokens().disabled_opacity, 0.65);
    for value in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
        let mut config = old.clone();
        config.tokens.disabled_opacity = value;
        assert!(config.resolve().is_err());
    }
}

#[test]
fn compact_line_height_inherits_and_rejects_invalid_values() {
    let mut cfg = ThemeConfig::for_mode(ThemeAppearance::Dark);
    assert_eq!(cfg.tokens.typography.leading_snug, 1.375);
    for invalid in [0.9, f32::NAN, f32::INFINITY, f32::MAX] {
        cfg.tokens.typography.leading_snug = invalid;
        assert!(cfg.clone().resolve().is_err());
    }
}

#[test]
fn component_metrics_inherit_defaults_and_reject_invalid_dimensions() {
    let theme = ThemeConfig::from_json(
        r#"{
        "mode":"dark",
        "tokens":{"metrics":{"table_row_height":60,"notification_gap":0,"chart_bar_max_width":30,"chart_bar_radius":3},"control":{"md":{"progress_height":9}}}
    }"#,
    )
    .unwrap()
    .resolve()
    .unwrap();
    assert_eq!(theme.metrics().focus_ring_width, px(2.));
    assert_eq!(theme.metrics().focus_halo_width, px(1.));
    assert_eq!(theme.metrics().invalid_halo_width, px(3.));
    assert_eq!(theme.metrics().table_row_height, px(60.));
    assert_eq!(theme.metrics().table_compact_row_height, px(36.));
    assert_eq!(theme.metrics().notification_gap, px(0.));
    assert_eq!(theme.metrics().chart_bar_max_width, px(30.));
    assert_eq!(theme.metrics().chart_bar_radius, px(3.));
    assert_eq!(theme.metrics().chart_height, px(240.));
    assert_eq!(theme.controls().md.progress_height, px(9.));
    assert_eq!(theme.controls().md.height, px(32.));
    for invalid in [
        r#"{"tokens":{"metrics":{"focus_ring_width":0}}}"#,
        r#"{"tokens":{"metrics":{"focus_halo_width":-1}}}"#,
        r#"{"tokens":{"metrics":{"invalid_halo_width":-1}}}"#,
        r#"{"tokens":{"metrics":{"table_row_height":0}}}"#,
        r#"{"tokens":{"metrics":{"table_compact_row_height":51}}}"#,
        r#"{"tokens":{"metrics":{"table_header_height":-1}}}"#,
        r#"{"tokens":{"metrics":{"splitter_hit_size":0}}}"#,
        r#"{"tokens":{"metrics":{"scrollbar_min_thumb":0}}}"#,
        r#"{"tokens":{"metrics":{"notification_width":-1}}}"#,
        r#"{"tokens":{"metrics":{"notification_gap":-1}}}"#,
        r#"{"tokens":{"metrics":{"chart_bar_ratio":0}}}"#,
        r#"{"tokens":{"metrics":{"chart_area_opacity":1.1}}}"#,
        r#"{"tokens":{"metrics":{"chart_bar_radius":-1}}}"#,
        r#"{"tokens":{"metrics":{"chart_line_width":0}}}"#,
        r#"{"tokens":{"control":{"sm":{"progress_height":0}}}}"#,
    ] {
        assert!(ThemeConfig::from_json(invalid).unwrap().resolve().is_err(), "{invalid}");
    }
    let mut cfg = ThemeConfig::default();
    cfg.tokens.metrics.table_row_height = px(f32::NAN);
    assert!(cfg.resolve().is_err());
}

#[test]
fn sparse_themes_inherit_without_losing_explicit_values() {
    let old = ThemeConfig::default().resolve().unwrap();
    let mut config = ThemeConfig::from_json(
        r##"{
        "colors": {
            "border": "#308041",
            "primary": "#1d4ed8",
            "chart-2": "#0a9384",
            "ball.run": "#1f1f21",
            "secondary": "#fef3c7",
            "sidebar-accent-foreground": "#9f1239"
        },
        "tokens": {"spacing": {"s12": 15}, "control": {"sm": {"height": 30}}}
    }"##,
    )
    .unwrap();
    config.colors.primary = config.colors.success;
    let t = config.resolve().unwrap();
    assert_eq!(t.primary, t.success);
    assert_eq!(t.border, gpui::rgb(0x308041).into());
    assert_eq!(t.sidebar_border, t.border);
    assert_eq!(t.chart_1, old.chart_1);
    assert_eq!(t.chart_2, gpui::rgb(0x0a9384).into());
    assert_eq!(t.chart_3, old.chart_3);
    assert_eq!(t.color("ball.run"), Some(gpui::rgb(0x1f1f21).into()));
    assert_eq!(t.secondary, gpui::rgb(0xfef3c7).into());
    assert_ne!(t.sidebar_accent_foreground, t.accent_foreground);
    assert_eq!(t.tokens().spacing.s12, px(15.));
    assert_eq!(t.tokens().spacing.s8, old.tokens().spacing.s8);
    assert_eq!(t.tokens().control.sm.height, px(30.));
    assert_eq!(t.tokens().control.sm.font_size, old.tokens().control.sm.font_size);
}

#[test]
fn changing_appearance_rebases_only_inherited_colors() {
    let light = ThemeConfig::default().resolve().unwrap();
    let dark = ThemeConfig::from_json(r#"{"mode":"dark"}"#).unwrap().resolve().unwrap();
    assert!(dark.is_dark());
    assert_ne!(light.background, dark.background);
    let mut config = ThemeConfig::from_json(r##"{"colors":{"card":"#ffffff"}}"##).unwrap();
    config.mode = ThemeAppearance::Dark;
    config.colors.ring = light.destructive;
    let changed = config.resolve().unwrap();
    assert_eq!(changed.card, light.background);
    assert_eq!(changed.background, dark.background);
    assert_eq!(changed.ring, light.destructive);
    assert_eq!(changed.primary, dark.primary);
}

#[test]
fn prepared_themes_share_a_snapshot_while_configs_keep_independent_defaults() {
    let mut config = ThemeConfig::for_mode(ThemeAppearance::Dark);
    config.tokens.font.size = px(18.);
    let night = config.resolve().unwrap();
    let copy = night.clone();
    assert!(std::ptr::eq(night.tokens(), copy.tokens()));
    assert!(std::ptr::eq(&*night, &*copy));
    assert_eq!(copy.appearance(), ThemeAppearance::Dark);
    assert_eq!(copy.font().size, px(18.));

    for json in [r#"{}"#, r#"{"mode":"dark","tokens":{}}"#] {
        let defaults = ThemeConfig::from_json(json).unwrap();
        assert_eq!(defaults.tokens.font.size, px(16.));
        assert_eq!(defaults.tokens.font.family.as_ref(), "system");
        assert!(defaults.tokens.font.features.tag_value_list().is_empty());
    }
}

#[test]
fn theme_errors_distinguish_invalid_names_from_invalid_tokens() {
    use crate::ThemeError;
    let invalid = ThemeConfig {
        name: String::new(),
        ..ThemeConfig::default()
    };
    let error = invalid.resolve().unwrap_err();
    assert!(matches!(error, ThemeError::InvalidName));
    assert_eq!(error.to_string(), "invalid theme name");

    let mut config = ThemeConfig::default();
    config.tokens.font.size = px(0.);
    let error = config.resolve().unwrap_err();
    let ThemeError::InvalidTokens(message) = &error else {
        panic!("expected invalid tokens, got {error}");
    };
    assert!(!message.is_empty());
    assert_eq!(error.to_string(), *message);
}

#[test]
fn bad_overrides_are_rejected_before_installation() {
    for invalid in [
        r#"[]"#,
        r#"["Nord","dark"]"#,
        r#"{"unknown":true}"#,
        r#"{"name":null}"#,
        r#"{"mode":"blue"}"#,
        r#"{"colors":{"primary":null}}"#,
        r#"{"colors":{"primary":"blue"}}"#,
        r#"{"colors":{"ball.run":null}}"#,
        r#"{"colors":{"ball.run":"invalid"}}"#,
        r#"{"tokens":{"spacing":{"md":12}}}"#,
        r#"{"tokens":{"spacing":{"1.5":6}}}"#,
        r#"{"tokens":{"radius":{"md":8}}}"#,
        r#"{"tokens":{"radius":{"2xl":18}}}"#,
        r#"{"tokens":{"control":{"sm":{"height":"large"}}}}"#,
    ] {
        assert!(ThemeConfig::from_json(invalid).is_err(), "accepted {invalid}");
    }
    for invalid in [r#"{"name":" "}"#, r#"{"tokens":{"spacing":{"s8":-1}}}"#] {
        assert!(ThemeConfig::from_json(invalid).unwrap().resolve().is_err());
    }
}

#[test]
fn path_errors_keep_the_path_and_the_original_cause() {
    use crate::{Theme, ThemeError};
    use std::{error::Error as _, path::Path};

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // A readable, non-JSON file exercises parsing without a temporary fixture.
    let path = root.join("Cargo.toml");
    let error = Theme::try_from(&path).unwrap_err();
    assert!(error.to_string().contains(&path.display().to_string()));
    let ThemeError::File { path: reported, source } = error else {
        panic!("missing file context");
    };
    assert_eq!(reported, path);
    assert!(source.source().unwrap().is::<serde_json::Error>());

    let missing = root.join("missing-theme.json");
    let error = Theme::try_from(&missing).unwrap_err();
    let ThemeError::File { path, source } = error else {
        panic!("missing file context");
    };
    assert_eq!(path, missing);
    assert!(source.source().unwrap().is::<std::io::Error>());
}

#[test]
fn file_text_and_object_inputs_resolve_to_the_same_theme() {
    use crate::Theme;
    use std::{fs::File, path::Path};

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("dark.json");
    let json = include_str!("../dark.json").to_owned();
    let object: serde_json::Value = serde_json::from_str(&json).unwrap();
    let expected = ThemeConfig::for_mode(ThemeAppearance::Dark).resolve().unwrap();
    for result in [
        Theme::try_from(path.as_path()),
        Theme::try_from(&path),
        Theme::try_from(File::open(&path).unwrap()),
        Theme::try_from(path),
        Theme::try_from(json.as_str()),
        Theme::try_from(&json),
        Theme::try_from(json),
        Theme::try_from(&object),
        Theme::try_from(object),
    ] {
        let theme = result.unwrap();
        assert_eq!(theme.name(), expected.name());
        assert_eq!(theme.appearance(), expected.appearance());
        assert_eq!(*theme, *expected);
        assert_eq!(theme.radius(), expected.radius());
        assert_eq!(theme.icon(), expected.icon());
    }
}

#[test]
fn preset_files_and_programmatic_themes_resolve_identically() {
    for (mode, file) in [
        (ThemeAppearance::Light, include_str!("../default.json")),
        (ThemeAppearance::Dark, include_str!("../dark.json")),
    ] {
        let preset = ThemeConfig::for_mode(mode).resolve().unwrap();
        let loaded = ThemeConfig::from_json(file).unwrap().resolve().unwrap();
        assert_eq!(preset.appearance(), loaded.appearance());
        assert_eq!(preset.name(), loaded.name());
        assert_eq!(*preset, *loaded);
        let mut fixed = ThemeConfig {
            colors: (*preset).clone().into(),
            ..ThemeConfig::default()
        };
        fixed.colors.primary = fixed.colors.success;
        let custom = fixed.resolve().unwrap();
        assert_eq!(custom.primary, preset.success);
        assert_eq!(custom.sidebar_primary, preset.sidebar_primary);
        assert_eq!(custom.primary_foreground, preset.primary_foreground);
    }
}
