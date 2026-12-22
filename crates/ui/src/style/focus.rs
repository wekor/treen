//! Keyboard focus indicators shared by interactive controls.

use gpui::*;
use treen_theme::{ActiveTheme as _, Theme};

/// An inset keyboard focus ring for cards and rows.
pub fn focus_ring(cx: &App) -> Vec<BoxShadow> {
    let theme = cx.theme();
    focus_ring_with_color(theme, theme.ring)
}

pub(crate) fn focus_ring_with_color(theme: &Theme, color: Hsla) -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(px(0.), px(0.), color)
            .spread_radius(theme.metrics().focus_ring_width)
            .inset(),
    ]
}

/// An outer keyboard focus ring for small controls.
pub fn halo(cx: &App) -> Vec<BoxShadow> {
    vec![halo_layer(cx)]
}

pub(super) fn halo_layer(cx: &App) -> BoxShadow {
    let theme = cx.theme();
    halo_with_color(theme, theme.ring.opacity(0.5))
}

pub(crate) fn halo_with_color(theme: &Theme, color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(0.), color).spread_radius(theme.metrics().focus_halo_width)
}

/// Show focus feedback when the keyboard was the last input method.
pub fn focus_visible(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

#[cfg(test)]
mod tests {
    use super::{focus_ring, focus_ring_with_color, halo, halo_with_color};
    use gpui::px;
    use treen_theme::ActiveTheme as _;

    #[test]
    fn focus_widths_follow_the_installed_theme_even_with_custom_colors() {
        let app = crate::tests::themed_app();
        app.update(|cx| {
            let config = treen_theme::ThemeConfig::from_json(
                r#"{"tokens":{"metrics":{"focus_ring_width":1.5,"focus_halo_width":4}}}"#,
            )
            .unwrap();
            config.resolve().unwrap().install(cx);
            let t = cx.theme();
            let inset = focus_ring(cx);
            assert!(inset[0].inset);
            assert_eq!(inset[0].spread_radius, px(1.5));
            assert_eq!(focus_ring_with_color(t, t.sidebar_ring)[0].spread_radius, px(1.5));
            let outer = halo(cx);
            assert!(!outer[0].inset);
            assert_eq!(outer[0].spread_radius, px(4.));
            assert_eq!(halo_with_color(t, t.destructive).spread_radius, px(4.));
        });
    }
}
