//! A controlled disclosure. Closing a panel returns focus only if it was inside.

mod accordion;
#[cfg(test)]
mod tests;

pub use accordion::{AccordionEntry, AccordionOptions, OnAccordionChange, accordion};

use crate::{OnToggle, Pressable};
use gpui::*;

/// A disclosure trigger and its mounted panel, scoped by the caller's ID.
/// The trigger sends the same absolute request for mouse, keyboard and accessible actions.
pub fn disclosure(
    id: ElementId,
    open: bool,
    disabled: bool,
    change: Option<OnToggle>,
    window: &mut Window,
    cx: &mut App,
) -> (Pressable, Option<Stateful<Div>>) {
    // The trigger and its panel share one lifetime. Only the trigger is a Tab stop.
    let (focus, scope) = window.with_global_id(id.clone(), |id, w| {
        w.with_element_state(id, |previous: Option<(FocusHandle, FocusHandle)>, _| {
            let pair = previous.unwrap_or_else(|| (cx.focus_handle(), cx.focus_handle().tab_stop(false)));
            (pair.clone(), pair)
        })
    });
    if !open && scope.contains_focused(window, cx) {
        if disabled {
            window.blur(cx);
        } else {
            focus.focus(window, cx);
        }
    }
    let mut trigger = Pressable::new((id.clone(), "trigger"))
        .track_focus(&focus)
        .aria_expanded(open)
        .disabled(disabled)
        .stop_click_propagation();
    if !disabled && let Some(change) = change {
        if window.is_a11y_active() {
            let action = if open {
                AccessibleAction::Collapse
            } else {
                AccessibleAction::Expand
            };
            let activate = change.clone();
            trigger = trigger.on_a11y_action(action, move |_, w, cx| activate(&!open, w, cx));
        }
        trigger = trigger.on_click(move |_, w, cx| change(&!open, w, cx));
    }
    let panel = open.then(|| div().id((id, "panel")).role(Role::Region).track_focus(&scope));
    (trigger, panel)
}
