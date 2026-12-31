//! Non-modal popup state. The trigger is a normal pressable and keeps its own focus target.

use super::{FocusReturn, POPUP_PRIORITY, PopupAction};
use gpui::*;
use std::cell::Cell;
use std::rc::Rc;

const CONTEXT: &str = "TreenPopover";

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", PopupAction::Dismiss, Some(CONTEXT))]);
}

/// A request to change visibility. A controlled owner can accept or reject the request.
pub type PopoverChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Visibility, trigger location and keyboard focus of a single mounted popover.
pub struct PopoverState {
    open: bool,
    controlled: bool,
    change: Option<PopoverChange>,
    bounds: Option<Bounds<Pixels>>,
    focus: FocusHandle,
    trigger: FocusReturn,
}

impl Focusable for PopoverState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PopoverState {
    /// Reconcile the caller's value without reporting it as a new user action.
    pub fn mount(
        id: ElementId,
        trigger: &FocusHandle,
        open: Option<bool>,
        change: Option<PopoverChange>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let state = window.use_keyed_state((id, "popover"), cx, |_, cx| Self {
            open: false,
            controlled: false,
            change: None,
            bounds: None,
            focus: cx.focus_handle(),
            trigger: FocusReturn::only_rendered(trigger),
        });
        state.update(cx, |s, cx| {
            s.trigger = FocusReturn::only_rendered(trigger);
            s.controlled = open.is_some();
            s.change = change;
            if let Some(open) = open
                && open != s.open
            {
                s.transition(open, window, cx);
            }
        });
        state
    }

    /// Whether the panel is currently shown.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Last measured bounds of the trigger in window coordinates.
    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.bounds
    }

    /// Track changes to the trigger, including scrolling and window resizes.
    pub fn set_bounds(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        if self.bounds != Some(bounds) {
            self.bounds = Some(bounds);
            if self.open {
                cx.notify();
            }
        }
    }

    /// Request a transition from the trigger.
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.request(!self.open, window, cx);
    }

    /// Request dismissal from a content action, an outside click or Escape.
    pub fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.request(false, window, cx);
        }
    }

    fn request(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.controlled {
            self.transition(open, window, cx);
            cx.notify();
        }
        if let Some(change) = &self.change {
            change(&open, window, cx);
        }
    }

    fn transition(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open = open;
        // During dismissal the old tree still knows which input belongs to this panel.
        if !open && !self.focus.contains_focused(window, cx) {
            return;
        }
        // Handle user input in dispatch order. Clicking another trigger dismisses the old
        // panel before the new one takes focus, even when both events share a frame.
        if !self.controlled {
            self.move_focus(window, cx);
            return;
        }
        // Controlled updates happen during layout. Wait for the new tree so an input
        // deliberately focused by the owner can keep focus.
        let current = window.focused(cx);
        let state = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            _ = state.update(cx, |s, cx| {
                if s.open == open && current == window.focused(cx) {
                    s.move_focus(window, cx);
                }
            });
        });
    }

    fn move_focus(&self, window: &mut Window, cx: &mut App) {
        if self.open {
            if !self.focus.contains_focused(window, cx) {
                self.focus.focus(window, cx);
            }
        } else if let Some(trigger) = self.trigger.resolve(window) {
            trigger.focus(window, cx);
        } else {
            window.blur(cx);
        }
    }

    /// Host a trigger as the first child. While open, schedule its panel during
    /// prepaint using the trigger's current bounds, even on the first frame.
    /// The callback receives an unstyled panel with focus and dismissal handlers.
    pub fn host_with_panel(
        state: Entity<Self>,
        id: ElementId,
        cx: &App,
        show: impl FnOnce(Bounds<Pixels>, Stateful<Div>, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        if !state.read(cx).is_open() {
            return div().id(id);
        }
        let show = Cell::new(Some(show));
        div()
            .on_children_prepainted(move |children, window, cx| {
                let (Some(&bounds), Some(show)) = (children.first(), show.take()) else {
                    return;
                };
                // The builder can read these bounds immediately. No follow-up frame is needed.
                if state.read(cx).bounds != Some(bounds) {
                    state.update(cx, |s, _| s.bounds = Some(bounds));
                }
                show(bounds, Self::panel(&state, bounds, cx), window, cx);
            })
            .id(id)
    }

    /// Attach dialog semantics and dismissal handlers to the caller's styled panel.
    pub fn panel(state: &Entity<Self>, bounds: Bounds<Pixels>, cx: &App) -> Stateful<Div> {
        let escape = state.clone();
        let outside = state.clone();
        div()
            .id(crate::input::TextSelection::scope_id("panel"))
            .role(Role::Dialog)
            .tab_group()
            .occlude()
            .key_context(CONTEXT)
            .track_focus(&state.read(cx).focus)
            .on_action(move |action: &PopupAction, window, cx| {
                if matches!(action, PopupAction::Dismiss) {
                    escape.update(cx, |s, cx| s.dismiss(window, cx));
                } else {
                    cx.propagate();
                }
            })
            .child(crate::dismiss_on_outside_press(Some(bounds), move |window, cx| {
                outside.update(cx, |s, cx| s.dismiss(window, cx));
            }))
    }
}

/// Align a panel corner with the opposite edge of its trigger. GPUI flips the offset at window edges.
pub fn anchored_popover(
    bounds: Bounds<Pixels>,
    anchor: Anchor,
    gap: Pixels,
    inset: Pixels,
    panel: impl IntoElement,
) -> impl IntoElement {
    let (axis, offset) = match anchor {
        Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight => (Axis::Vertical, point(px(0.), -gap)),
        Anchor::TopLeft | Anchor::TopCenter | Anchor::TopRight => (Axis::Vertical, point(px(0.), gap)),
        Anchor::LeftCenter => (Axis::Horizontal, point(gap, px(0.))),
        Anchor::RightCenter => (Axis::Horizontal, point(-gap, px(0.))),
    };
    deferred(
        anchored()
            .anchor(anchor)
            .attach(bounds, anchor.other_side_along(axis))
            .offset(offset)
            .snap_to_window_with_margin(inset)
            .child(panel),
    )
    .with_priority(POPUP_PRIORITY)
}
