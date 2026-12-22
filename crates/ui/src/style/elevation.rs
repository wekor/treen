//! Shadows for cards, menus and floating surfaces.

use gpui::*;
use treen_theme::ActiveTheme as _;

fn card_shadow_color(theme: &treen_theme::Theme) -> Hsla {
    Hsla::black().opacity(if theme.is_dark() { 0.21 } else { 0.035 })
}

pub(crate) fn drop_shadow_color(theme: &treen_theme::Theme) -> Hsla {
    Hsla::black().opacity(if theme.is_dark() { 0.4 } else { 0.12 })
}

pub(crate) fn soft_layer(color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(1.), color).blur_radius(px(2.))
}

/// A shallow shadow for cards and floating controls.
pub fn soft_shadow(cx: &App) -> Vec<BoxShadow> {
    vec![soft_layer(card_shadow_color(cx.theme()))]
}

pub(crate) fn control_shadow(ringed: bool, cx: &App) -> Vec<BoxShadow> {
    if ringed {
        vec![soft_layer(card_shadow_color(cx.theme())), super::focus::halo_layer(cx)]
    } else {
        soft_shadow(cx)
    }
}

/// Two shadow layers for menus and floating surfaces.
pub(crate) fn menu_shadow(cx: &App) -> [BoxShadow; 2] {
    let c = drop_shadow_color(cx.theme());
    [(4., 6., -1.), (2., 4., -2.)].map(|(y, blur, spread)| BoxShadow {
        color: c,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    })
}

/// The shared two-layer shadow for sheets and notifications.
pub(crate) fn large_shadow(color: Hsla) -> [BoxShadow; 2] {
    [(10., 15., -3.), (4., 6., -4.)].map(|(y, blur, spread)| BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    })
}

/// Floating surfaces without a border use a thin ring over the same shadow as a menu.
pub fn surface_shadow(cx: &App) -> Vec<BoxShadow> {
    let ring = BoxShadow {
        color: cx.theme().foreground.opacity(0.1),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    };
    let [far, near] = menu_shadow(cx);
    vec![ring, far, near]
}
