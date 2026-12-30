//! Keyboard focus and pointer isolation for a window's active modal.

use super::FocusReturn;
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

/// One layer's focus handle and the control to return to when it closes.
pub struct ModalScope {
    /// Track this handle on the modal host.
    pub handle: FocusHandle,
    back: Option<FocusReturn>,
}

/// Focus transfers shared by all modal layers in one window.
#[derive(Default)]
pub struct ModalFocus {
    pending: Option<(usize, FocusReturn)>,
}

impl ModalFocus {
    /// Insert a scope below its immediate neighbor or inherit a pending return at the top.
    pub fn open(
        &mut self,
        handle: FocusHandle,
        focused: Option<FocusHandle>,
        above: Option<&mut ModalScope>,
    ) -> ModalScope {
        self.insert(handle, focused, above, None)
    }

    /// Track whether the previous control is mounted so a removed control
    /// cannot reclaim focus, including during a deferred exit.
    pub fn open_in(
        &mut self,
        handle: FocusHandle,
        focused: Option<FocusHandle>,
        above: Option<&mut ModalScope>,
        window: &Window,
    ) -> ModalScope {
        self.insert(handle, focused, above, Some(window))
    }

    fn insert(
        &mut self,
        handle: FocusHandle,
        focused: Option<FocusHandle>,
        above: Option<&mut ModalScope>,
        window: Option<&Window>,
    ) -> ModalScope {
        let capture = |handle: &FocusHandle| match window {
            Some(window) => FocusReturn::capture(handle, window),
            None => FocusReturn {
                handle: handle.downgrade(),
                require_rendered: false,
            },
        };
        let back = if let Some(above) = above {
            above.back.replace(capture(&handle))
        } else {
            let pending = self.pending.take();
            focused
                .as_ref()
                .map(capture)
                .or_else(|| pending.map(|(_, target)| target))
        };
        ModalScope { handle, back }
    }

    /// Splice out a covered scope. Return whether the caller should blur the window now.
    pub fn close(
        &mut self,
        id: usize,
        scope: &mut ModalScope,
        above: Option<&mut ModalScope>,
        focused: Option<&FocusHandle>,
        window: &Window,
    ) -> bool {
        if let Some(above) = above {
            above.back = scope.back.take();
            return false;
        }
        if focused.is_some_and(|f| f != &scope.handle && !scope.handle.contains(f, window)) {
            return false;
        }
        self.pending = scope.back.take().map(|target| (id, target));
        true
    }

    /// Consume only this exit's pending return. An explicit focus change always wins.
    pub fn take_return(&mut self, id: usize, focused: bool) -> Option<WeakFocusHandle> {
        self.take_pending(id, focused).map(|target| target.handle)
    }

    /// Resolve the current exit's return after the last frame. A remaining
    /// modal provides the fallback when the trigger has disappeared.
    pub fn return_target(
        &mut self,
        id: usize,
        focused: bool,
        window: &Window,
        fallback: Option<FocusHandle>,
    ) -> Option<FocusHandle> {
        self.take_pending(id, focused)?.resolve(window).or(fallback)
    }

    fn take_pending(&mut self, id: usize, focused: bool) -> Option<FocusReturn> {
        let (_, target) = self.pending.take_if(|(owner, _)| *owner == id)?;
        (!focused).then_some(target)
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
