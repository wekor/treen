//! Focusable rows and cards share the activation behavior of buttons.

use gpui::{App, ElementId, InteractiveElement as _, Styled as _, phi};
pub use treen_base::Pressable as Clickable;

/// A card or row with keyboard activation and a focus ring.
pub fn clickable(id: impl Into<ElementId>, cx: &App) -> Clickable {
    styled(Clickable::new(id), cx)
}

pub(super) fn styled(control: Clickable, cx: &App) -> Clickable {
    let ring = super::focus_ring(cx);
    control
        .flex()
        .items_stretch()
        .justify_start()
        .line_height(phi())
        .cursor_pointer()
        .focus_visible(move |s| s.shadow(ring))
}
