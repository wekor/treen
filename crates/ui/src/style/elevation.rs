//! Shadows for cards, menus and floating surfaces.

use gpui::*;
use treen_theme::ActiveTheme as _;

fn card_shadow_color(theme: &treen_theme::Theme) -> Hsla {
    Hsla::black().opacity(if theme.is_dark() { 0.21 } else { 0.035 })
}

pub(crate) fn drop_shadow_color(theme: &treen_theme::Theme) -> Hsla {
    Hsla::black().opacity(if theme.is_dark() { 0.4 } else { 0.12 })
}

/// Keep GPUI's preset offsets and spread. Nova's CSS blur is twice the renderer's sigma.
pub(crate) fn theme_shadow<T: Styled>(mut element: T, color: Hsla) -> T {
    for layer in element.style().box_shadow.iter_mut().flatten() {
        layer.color = color;
        layer.blur_radius *= 0.5;
    }
    element
}

pub(crate) fn soft_layer(color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(1.), color).blur_radius(px(1.))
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

/// Paint the outline over the backdrop without taking space inside the surface.
pub(crate) fn surface_ring(cx: &App) -> BoxShadow {
    BoxShadow::new(px(0.), px(0.), cx.theme().foreground.opacity(0.1)).spread_radius(super::BORDER_WIDTH)
}

/// GPUI paints layers in order. Keep the edge above both shadows in dark themes.
pub(crate) fn ringed_shadow<T: Styled>(element: T, cx: &App) -> T {
    let mut element = theme_shadow(element, drop_shadow_color(cx.theme()));
    element
        .style()
        .box_shadow
        .get_or_insert_default()
        .push(surface_ring(cx));
    element
}

/// Floating surfaces without a border use a thin ring over the same shadow as a menu.
pub fn surface_shadow(cx: &App) -> Vec<BoxShadow> {
    ringed_shadow(StyleRefinement::default().shadow_md(), cx)
        .box_shadow
        .unwrap_or_default()
}
