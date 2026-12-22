use super::Motion;
use crate::{ThemeAppearance, ThemeConfig};
use gpui::px;
use std::time::Duration;

#[test]
fn default_curves_match_their_control_points() {
    let motion = Motion::default();
    for step in 0..=1000 {
        let u = step as f32 / 1000.;
        let cubic = |first: f32, second: f32| {
            3. * (1. - u).powi(2) * u * first + 3. * (1. - u) * u.powi(2) * second + u.powi(3)
        };
        assert!(((motion.easing_move)(cubic(0.2, 0.)) - cubic(0., 1.)).abs() < 1e-6);
        assert!(((motion.easing_standard)(cubic(0.25, 0.25)) - cubic(0.1, 1.)).abs() < 1e-6);
    }
    assert_eq!((motion.easing_out)(0.5), 0.875);
    assert!((motion.easing_overshoot)(0.5) > 1.);
}

#[test]
fn motion_overrides_are_partial_and_validated() {
    let theme = ThemeConfig::from_json(r#"{"tokens":{"motion":{"popup_ms":125}}}"#)
        .unwrap()
        .resolve()
        .unwrap();
    let motion = theme.motion_tokens();
    assert_eq!(motion.duration_popup, Duration::from_millis(125));
    assert_eq!(motion.duration_normal, Motion::default().duration_normal);
    assert_eq!((motion.easing_move)(1.), 1.);
    let invalid = ThemeConfig::from_json(r#"{"tokens":{"motion":{"control_ms":0}}}"#).unwrap();
    assert!(invalid.resolve().is_err());
    assert!(ThemeConfig::from_json(r#"{"tokens":{"motion":{"pop_ms":125}}}"#).is_err());
}

#[test]
fn motion_groups_keep_defaults_when_a_host_only_overrides_one_setting() {
    let ms = Duration::from_millis;
    for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        let theme = ThemeConfig::for_mode(mode).resolve().unwrap();
        let motion = theme.motion_tokens();
        assert_eq!(motion.entrance.stagger, ms(80));
        assert_eq!(motion.entrance.duration, ms(500));
        assert_eq!(motion.entrance.distance, px(18.));
        assert_eq!(motion.scrollbar.show, ms(300));
        assert_eq!(motion.scrollbar.hide, ms(500));
        assert_eq!(motion.scrollbar.expand, ms(300));
        assert_eq!(motion.scrollbar.idle, ms(2000));
        assert_eq!(motion.loading.spinner, ms(800));
        assert_eq!(motion.loading.progress, ms(1000));
        assert_eq!(motion.loading.skeleton, ms(2000));
    }
    let theme = ThemeConfig::from_json(
        r#"{"tokens":{"motion":{
            "entrance":{"stagger_ms":0,"distance":0},
            "scrollbar":{"idle_ms":750},
            "loading":{"progress_ms":625}
        }}}"#,
    )
    .unwrap()
    .resolve()
    .unwrap();
    let motion = theme.motion_tokens();
    assert_eq!(motion.entrance.stagger, Duration::ZERO);
    assert_eq!(motion.entrance.distance, px(0.));
    assert_eq!(motion.entrance.duration, ms(500));
    assert_eq!(motion.scrollbar.idle, ms(750));
    assert_eq!(motion.scrollbar.hide, ms(500));
    assert_eq!(motion.loading.progress, ms(625));
    assert_eq!(motion.loading.spinner, ms(800));
}

#[test]
fn motion_groups_reject_unknown_keys_invalid_periods_and_distances() {
    for (group, key) in [
        ("entrance", "duration_ms"),
        ("scrollbar", "show_ms"),
        ("scrollbar", "hide_ms"),
        ("scrollbar", "expand_ms"),
        ("scrollbar", "idle_ms"),
        ("loading", "spinner_ms"),
        ("loading", "progress_ms"),
        ("loading", "skeleton_ms"),
    ] {
        let json = serde_json::json!({"tokens":{"motion":{(group):{(key):0}}}});
        let config = ThemeConfig::from_json(&json.to_string()).unwrap();
        assert!(
            config
                .resolve()
                .unwrap_err()
                .to_string()
                .contains(&format!("motion.{group}.{key}"))
        );
    }
    for value in [-1., f32::NAN, f32::INFINITY] {
        let mut config = ThemeConfig::default();
        config.tokens.motion.entrance.distance = px(value);
        assert!(
            config
                .resolve()
                .unwrap_err()
                .to_string()
                .contains("motion.entrance.distance")
        );
    }
    assert!(ThemeConfig::from_json(r#"{"tokens":{"motion":{"loading":{"spin_ms":125}}}}"#).is_err());
}
