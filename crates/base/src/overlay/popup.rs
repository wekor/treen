//! Shared popup commands, keyboard bindings and anchored placement.

use crate::Step;
use gpui::*;

/// Keep popups above modal surfaces but below tooltips.
pub const POPUP_PRIORITY: usize = 100;

/// Add as the first child of an occluding popup. A press in a deferred child
/// menu belongs to that menu, even when it lies beyond the parent panel.
/// Pass the trigger bounds if the trigger handles its own toggle.
pub fn dismiss_on_outside_press(
    trigger: Option<Bounds<Pixels>>,
    dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    canvas(
        |_, window, _| {
            let viewport = Bounds::new(Point::default(), window.viewport_size());
            window.insert_hitbox(viewport, HitboxBehavior::Normal)
        },
        move |panel, hitbox, window, _| {
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || window.has_active_prompt() {
                    return;
                }
                let at = event.position;
                if panel.contains(&at) || trigger.is_some_and(|bounds| bounds.contains(&at)) {
                    return;
                }
                // A clipped panel cannot cover the entire viewport. Inside its
                // mask, let GPUI skip hits occluded by a child popup.
                if !hitbox.content_mask.bounds.contains(&at) || hitbox.is_hovered(window) {
                    dismiss(window, cx);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

/// Keyboard and assistive technology commands for a popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Action)]
#[action(namespace = treen, no_json)]
pub enum PopupAction {
    /// Open a closed combo box without committing a value.
    Open,
    /// Move the active descendant.
    Move(Step),
    /// Activate the highlighted item, or open a closed combo box.
    Confirm,
    /// Close without activating an item.
    Dismiss,
    /// Close before continuing keyboard traversal.
    Traverse {
        /// Shift-Tab moves backwards.
        backwards: bool,
    },
}

// Navigation and activation may have a narrower scope than dismissal and traversal.
pub(super) fn bind_keys(cx: &mut App, scope: &str, controls: &str) {
    use PopupAction::*;
    cx.bind_keys([
        KeyBinding::new("up", Move(Step::Previous), Some(controls)),
        KeyBinding::new("down", Move(Step::Next), Some(controls)),
        KeyBinding::new("home", Move(Step::First), Some(controls)),
        KeyBinding::new("end", Move(Step::Last), Some(controls)),
        KeyBinding::new("enter", Confirm, Some(controls)),
        KeyBinding::new("space", Confirm, Some(controls)),
        KeyBinding::new("escape", Dismiss, Some(scope)),
        KeyBinding::new("tab", Traverse { backwards: false }, Some(scope)),
        KeyBinding::new("shift-tab", Traverse { backwards: true }, Some(scope)),
    ]);
}

/// An anchored popup flips above the trigger when there is more space there.
/// The owning view supplies the gap and inset in its theme's units.
pub fn anchored_popup(
    trigger: Bounds<Pixels>,
    gap: Pixels,
    inset: Pixels,
    content: impl IntoElement,
) -> impl IntoElement {
    super::anchored_popover(trigger, Anchor::TopLeft, gap, inset, content)
}
