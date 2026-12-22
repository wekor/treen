//! Keyboard focus and pointer isolation for a window's active modal.

use gpui::*;
use std::rc::Rc;

const CONTEXT: &str = "TreenModal";

#[derive(Debug, Clone, PartialEq, Action)]
#[action(namespace = treen, no_json)]
enum ModalAction {
    Dismiss,
    Next,
    Previous,
}

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", ModalAction::Dismiss, Some(CONTEXT)),
        KeyBinding::new("tab", ModalAction::Next, Some(CONTEXT)),
        KeyBinding::new("shift-tab", ModalAction::Previous, Some(CONTEXT)),
    ]);
}

/// Advance through the rendered tab order inside a modal, in either direction.
/// A modal without any enabled controls retains focus on its container.
pub fn focus_within(scope: &FocusHandle, backwards: bool, window: &mut Window, cx: &mut App) {
    let advance = if backwards {
        Window::focus_prev
    } else {
        Window::focus_next
    };
    let mut first = None;
    loop {
        advance(window, cx);
        if scope.contains_focused(window, cx) && !scope.is_focused(window) {
            return;
        }
        let current = window.focused(cx);
        if current.is_none() || current == first {
            scope.focus(window, cx);
            return;
        }
        if first.is_none() {
            first = current;
        }
    }
}

/// A modal host. The caller owns the stack, the panel and the decision to accept a dismissal.
pub struct Modal {
    /// Stable focus scope for this presentation.
    pub focus: FocusHandle,
    /// Distinguish an urgent confirmation from an ordinary dialog.
    pub alert: bool,
    /// Only the frontmost surface may handle dismissal and traversal.
    pub topmost: bool,
    /// A primary press on the backdrop can request cancellation.
    pub dismiss_on_backdrop: bool,
}

impl Modal {
    /// Attach a full-size backdrop behind the caller's panel. The panel must occlude the backdrop.
    pub fn host(
        self,
        id: impl Into<ElementId>,
        backdrop: impl IntoElement,
        dismiss: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let mut host = div()
            .id(id)
            .role(if self.alert { Role::AlertDialog } else { Role::Dialog })
            .tab_group()
            .track_focus(&self.focus);
        let dismiss = Rc::new(dismiss);
        if self.topmost {
            let cancel = dismiss.clone();
            let scope = self.focus;
            host = host
                .key_context(CONTEXT)
                .a11y_synthetic_children(|tree| tree.parent_node().set_modal())
                .on_action(move |action: &ModalAction, window, cx| match action {
                    ModalAction::Dismiss => cancel(window, cx),
                    ModalAction::Next => focus_within(&scope, false, window, cx),
                    ModalAction::Previous => focus_within(&scope, true, window, cx),
                });
        }
        let closes = self.topmost && self.dismiss_on_backdrop && !self.alert;
        host.child(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .on_any_mouse_down(move |event, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    if closes && event.button == MouseButton::Left {
                        dismiss(window, cx);
                    }
                })
                .child(backdrop),
        )
    }
}
