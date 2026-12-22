//! Shared activation for controlled, boolean-valued controls.

use crate::Pressable;
use gpui::{App, ElementId, Role, StatefulInteractiveElement, Toggled, Window};
use std::rc::Rc;

/// Receives the proposed next value. The owner decides whether to apply it.
pub type OnToggle = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A mixed checkbox takes precedence over `checked` and proposes `true` on activation.
/// Any additional click listeners run after the change callback.
pub fn checkbox(id: impl Into<ElementId>, checked: bool, mixed: bool, change: Option<OnToggle>) -> Pressable {
    let state = if mixed { Toggled::Mixed } else { checked.into() };
    control(id.into(), Role::CheckBox, state, change)
}

/// A binary switch proposes the inverse of `on` before notifying additional click listeners.
pub fn switch(id: impl Into<ElementId>, on: bool, change: Option<OnToggle>) -> Pressable {
    control(id.into(), Role::Switch, on.into(), change)
}

fn control(id: ElementId, role: Role, state: Toggled, change: Option<OnToggle>) -> Pressable {
    let control = Pressable::new(id)
        .role(role)
        .aria_toggled(state)
        .stop_click_propagation();
    let Some(change) = change else {
        return control;
    };
    let next = state != Toggled::True;
    control.on_click(move |_, window, cx| change(&next, window, cx))
}
