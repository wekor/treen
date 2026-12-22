//! Controlled combo box activation and keyboard handling.

use super::{PopupAction, popup};
use gpui::*;
use std::rc::Rc;

const CONTEXT: &str = "TreenSelect";

pub(super) fn bind_keys(cx: &mut App) {
    // Let an embedded editor decide which navigation and activation keys to forward.
    popup::bind_keys(cx, CONTEXT, &format!("{CONTEXT} && !{}", crate::input::CONTEXT));
    let secondary = if cx.platform_info().is_mac() {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    cx.bind_keys([KeyBinding::new(secondary, PopupAction::Confirm, Some(CONTEXT))]);
}

/// Build a controlled combo box. The trigger and its popup share the same action scope.
/// Expanded and collapsed requests are absolute, so duplicate requests cannot toggle twice.
pub fn combo_box(
    id: impl Into<ElementId>,
    focus: &FocusHandle,
    open: bool,
    disabled: bool,
    handle: impl Fn(PopupAction, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut root = div().id(id).role(Role::ComboBox).aria_expanded(open && !disabled);
    if disabled {
        return root
            .a11y_synthetic_children(|tree| tree.parent_node().set_disabled())
            .on_mouse_down(MouseButton::Left, crate::interaction::block_primary_press);
    }
    let handle = Rc::new(handle);
    let click = handle.clone();
    let change = handle.clone();
    let (action, request) = if open {
        (AccessibleAction::Collapse, PopupAction::Dismiss)
    } else {
        (AccessibleAction::Expand, PopupAction::Open)
    };
    root = root
        .key_context(CONTEXT)
        .track_focus(&focus.clone().tab_stop(true))
        .on_a11y_action(AccessibleAction::Click, move |_, w, cx| click(request, w, cx))
        .on_a11y_action(action, move |_, w, cx| change(request, w, cx));
    root.on_action(move |action: &PopupAction, window, cx| match *action {
        PopupAction::Dismiss | PopupAction::Traverse { .. } if !open => cx.propagate(),
        PopupAction::Move(_) | PopupAction::Confirm if !open => handle(PopupAction::Open, window, cx),
        action => handle(action, window, cx),
    })
}
