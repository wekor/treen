//! Date fields reuse the combo box trigger and non-modal popover focus policy.

use crate::{
    ControlState, PopoverState, PopupAction, Pressable,
    calendar::OnSelect,
    combo_box, focus_within,
    interaction::{focus_on_press, stored_focus},
};
use gpui::*;
use std::rc::Rc;

const PANEL: &str = "TreenDatePanel";

#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = treen, no_json)]
pub(crate) struct TraverseDates {
    backwards: bool,
}

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", TraverseDates { backwards: false }, Some(PANEL)),
        KeyBinding::new("shift-tab", TraverseDates { backwards: true }, Some(PANEL)),
        KeyBinding::new("escape", PopupAction::Dismiss, Some(PANEL)),
    ]);
}

/// Interaction for one mounted picker. The owner's value never changes on dismissal.
pub struct DatePicker {
    popup: Entity<PopoverState>,
    focus: FocusHandle,
    state: ControlState,
}

impl Focusable for DatePicker {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DatePicker {
    /// A disabled or read-only trigger cannot retain an open calendar.
    pub fn mount(id: ElementId, state: impl Into<ControlState>, window: &mut Window, cx: &mut App) -> Self {
        let state = state.into();
        let focus = stored_focus(&id, window, cx);
        let closed = (state.disabled || state.read_only).then_some(false);
        let popup = PopoverState::mount(id, &focus, closed, None, window, cx);
        Self { focus, popup, state }
    }

    /// The trigger has keyboard focus or owns an open panel.
    pub fn focused(&self, window: &Window, cx: &App) -> bool {
        !self.state.disabled && (self.focus.is_focused(window) || self.popup.read(cx).is_open())
    }

    /// A focusable combo box. Place the styled field inside it, with the panel as a sibling.
    /// Finish the styled trigger with [`crate::control_root`] if it can become disabled.
    pub fn trigger(&self, cx: &App) -> Stateful<Div> {
        if self.state.read_only && !self.state.disabled {
            // Keep the same focus handle, but drop GPUI's pending press on the editable trigger.
            return div()
                .id("date-read-only")
                .role(Role::ComboBox)
                .aria_expanded(false)
                .track_focus(&self.focus.clone().tab_stop(true))
                .a11y_synthetic_children(|tree| tree.parent_node().set_read_only())
                .on_mouse_down(MouseButton::Left, focus_on_press(self.focus.clone()));
        }
        let popup = self.popup.clone();
        let open = popup.read(cx).is_open();
        let field = combo_box(
            "date-trigger",
            &self.focus,
            open,
            self.state.disabled,
            move |action, w, cx| {
                popup.update(cx, |s, cx| match action {
                    PopupAction::Open if !s.is_open() => s.toggle(w, cx),
                    PopupAction::Open => {}
                    PopupAction::Dismiss | PopupAction::Confirm => s.dismiss(w, cx),
                    PopupAction::Move(_) | PopupAction::Traverse { .. } => cx.propagate(),
                });
            },
        );
        if self.state.disabled {
            return field;
        }
        let popup = self.popup.clone();
        field.on_click(move |_, w, cx| {
            popup.update(cx, |s, cx| s.toggle(w, cx));
            cx.stop_propagation();
        })
    }

    /// Return focus to the trigger and discard any draft before requesting a clear.
    /// Mount this button beside the trigger so it has its own keyboard target.
    pub fn clear_button(&self, clear: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Pressable {
        let popup = self.popup.clone();
        let focus = self.focus.clone();
        Pressable::new("date-clear")
            .disabled(self.state.disabled || self.state.read_only)
            .stop_click_propagation()
            .on_click(move |event, window, cx| {
                popup.update(cx, |s, cx| s.dismiss(window, cx));
                focus.focus(window, cx);
                clear(event, window, cx);
            })
    }

    /// Track only the field, excluding the deferred panel. Use [Self::host_with_panel]
    /// to position the panel during the same frame.
    pub fn host(&self, id: ElementId) -> Stateful<Div> {
        let popup = self.popup.clone();
        div()
            .on_children_prepainted(move |children, _, cx| {
                if let Some(&bounds) = children.first() {
                    popup.update(cx, |s, cx| s.set_bounds(bounds, cx));
                }
            })
            .id(id)
    }

    /// Visible panel and the latest field bounds, or none while closed.
    pub fn panel(&self, cx: &App) -> Option<(Bounds<Pixels>, Stateful<Div>)> {
        let state = self.popup.read(cx);
        let bounds = state.bounds().filter(|_| state.is_open())?;
        let panel = PopoverState::panel(&self.popup, bounds, cx);
        Some((bounds, self.date_panel(panel, cx)))
    }

    /// Host the field as the first child and schedule the open calendar at its
    /// current bounds. The callback runs in prepaint and can attach the selection handler.
    pub fn host_with_panel(
        self,
        id: ElementId,
        cx: &App,
        show: impl FnOnce(&Self, Bounds<Pixels>, Stateful<Div>, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        PopoverState::host_with_panel(self.popup.clone(), id, cx, move |bounds, panel, window, cx| {
            show(&self, bounds, self.date_panel(panel, cx), window, cx);
        })
    }

    fn date_panel(&self, panel: Stateful<Div>, cx: &App) -> Stateful<Div> {
        let focus = self.panel_focus(cx);
        panel
            .key_context(PANEL)
            .on_action(move |action: &TraverseDates, w, cx| focus_within(&focus, action.backwards, w, cx))
    }

    /// The panel takes initial focus. Hand it to the grid once, without stealing it from a preset.
    pub fn panel_focus(&self, cx: &App) -> FocusHandle {
        self.popup.focus_handle(cx)
    }

    /// Both presets and the grid close the panel before reporting a complete choice.
    pub fn selection(&self, select: Option<OnSelect>) -> OnSelect {
        let popup = self.popup.clone();
        Rc::new(move |value, w, cx| {
            if popup.read(cx).is_open() {
                popup.update(cx, |s, cx| s.dismiss(w, cx));
                if let Some(select) = &select {
                    select(value, w, cx);
                }
            }
        })
    }
}
