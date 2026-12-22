//! Keyboard context and accessible focus for menus.

use super::{PopupAction, popup};
use gpui::*;

const CONTEXT: &str = "TreenMenu";

pub(super) fn bind_keys(cx: &mut App) {
    popup::bind_keys(cx, CONTEXT, CONTEXT);
}

/// A single focus target for a menu that reports its active descendant.
pub fn menu(
    id: impl Into<ElementId>,
    focus: &FocusHandle,
    handle: impl Fn(&PopupAction, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Menu)
        .key_context(CONTEXT)
        .track_focus(focus)
        .on_action(handle)
        .occlude()
}
