//! Tab traversal for focused controls and for windows without an initial focus target.

use gpui::*;

pub(super) const CONTEXT: &str = "TreenWindow";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = treen, no_json)]
pub(super) enum Traverse {
    Next,
    Previous,
}

impl Traverse {
    pub(super) fn handle(&self, window: &mut Window, cx: &mut App) {
        traverse(*self == Self::Previous, window, cx);
    }
}

/// Continue Tab traversal from a popup trigger, respecting an enclosing modal.
pub(crate) fn traverse(backwards: bool, window: &mut Window, cx: &mut App) {
    let scope = crate::overlay::focus_scope(window, cx);
    if let Some(scope) = scope {
        treen_base::focus_within(&scope, backwards, window, cx);
    } else if backwards {
        window.focus_prev(cx);
    } else {
        window.focus_next(cx);
    }
}

pub(super) fn ensure_bindings(cx: &mut App) {
    // This private action disappears when a host clears GPUI's keymap. Check the
    // original bindings so disabling Tab doesn't cause the entire map to be rebound.
    let keymap = cx.key_bindings();
    if keymap.borrow().bindings().any(|b| b.action().as_any().is::<Traverse>()) {
        return;
    }

    // GPUI appends bindings and breaks context-depth ties in reverse insertion order.
    // Install our defaults below the host's complete rule set, including NoAction and Unbind.
    let host: Vec<_> = keymap.borrow().bindings().cloned().collect();
    if !host.is_empty() {
        cx.clear_key_bindings();
    }
    cx.bind_keys([
        KeyBinding::new("tab", Traverse::Next, Some(CONTEXT)),
        KeyBinding::new("shift-tab", Traverse::Previous, Some(CONTEXT)),
    ]);
    treen_base::bind_keys(cx);
    crate::menu::bind_keys(cx);
    crate::notification::bind_keys(cx);
    if !host.is_empty() {
        cx.bind_keys(host);
    }
}

// With no focused element GPUI dispatches at the root, above our window context.
// Resolve the same bindings as a focused control before entering the tab order.
fn initial_traversal(event: &KeystrokeEvent, cx: &App) -> Option<Traverse> {
    let mut contexts = event.context_stack.clone();
    let mut surface = KeyContext::default();
    surface.add(CONTEXT);
    contexts.push(surface);
    let (bindings, pending) = cx
        .key_bindings()
        .borrow()
        .bindings_for_input(std::slice::from_ref(&event.keystroke), &contexts);
    if pending {
        return None;
    }
    bindings.first()?.action().as_any().downcast_ref::<Traverse>().copied()
}

// GPUI observes keys app-wide. Filter ordinary typing before checking the
// registered root, so other windows are never updated for each keystroke.
pub(super) fn observe_initial_traversal(owns: fn(&Window, &App) -> bool, cx: &mut App) -> Subscription {
    cx.observe_keystrokes(move |event, window, cx| {
        if event.keystroke.key == "tab"
            && event.action.is_none()
            && window.focused(cx).is_none()
            && owns(window, cx)
            && let Some(action) = initial_traversal(event, cx)
        {
            action.handle(window, cx);
        }
    })
}
