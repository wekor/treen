//! Trigger and list box behavior, including focus, dismissal and keyboard navigation.

use super::{SelectState, SelectableItem};
use crate::{PopupAction, Step, combo_box, dismiss_on_outside_press, input::Navigation};
use gpui::*;

impl<T: SelectableItem> SelectState<T> {
    /// Keyboard navigation moves through filtered rows. The highlight tracks the original item.
    pub(super) fn move_highlight(&mut self, step: Step, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.typeahead.clear();
        let current = self.highlighted_row();
        let Some(row) = step.bounded(self.filtered_indices.len(), current) else {
            return;
        };
        self.highlight(row, cx);
    }

    fn type_to_select(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open || self.searchable || !self.menu_focus.is_focused(window) {
            return;
        }
        let current = self.highlighted_row();
        let label = |row: usize| Some(self.items[self.filtered_indices[row]].label());
        if let Some(row) = self
            .typeahead
            .find(event, self.filtered_indices.len(), current, label, window, cx)
        {
            self.highlight(row, cx);
        }
    }

    fn highlight(&mut self, row: usize, cx: &mut Context<Self>) {
        self.highlighted_index = Some(self.filtered_indices[row]);
        self.list.reveal(row);
        cx.notify();
    }

    fn command(&mut self, action: PopupAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            PopupAction::Open => self.open_menu(window, cx),
            PopupAction::Dismiss | PopupAction::Traverse { .. } => self.close_menu(window, cx),
            PopupAction::Confirm => self.confirm_highlighted(window, cx),
            PopupAction::Move(step) => self.move_highlight(step, cx),
        }
    }

    pub(super) fn confirm_highlighted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.highlighted_index {
            self.pick(index, self.revision, window, cx);
        }
    }
}

/// Attach trigger semantics and actions. The host continues Tab traversal in its own focus scope.
pub fn trigger<T: SelectableItem>(
    state: &Entity<SelectState<T>>,
    disabled: bool,
    traverse: fn(bool, &mut Window, &mut App),
    cx: &App,
) -> Stateful<Div> {
    let current = state.read(cx);
    let target = state.clone();
    combo_box(
        ("select", state.entity_id()),
        &current.focus,
        current.open,
        disabled,
        move |action, window, cx| {
            target.update(cx, |s, cx| s.command(action, window, cx));
            if let PopupAction::Traverse { backwards } = action {
                traverse(backwards, window, cx);
            }
        },
    )
}

/// Bind focus and dismissal to the list box. Keep IME composition, Home, End
/// and spaces in the text editor when search is enabled.
pub fn listbox<T: SelectableItem>(state: &Entity<SelectState<T>>, cx: &App) -> Stateful<Div> {
    let current = state.read(cx);
    let dismiss = state.clone();
    let menu = div()
        .id(("select-menu", state.entity_id()))
        .role(Role::ListBox)
        .occlude()
        .track_focus(&current.menu_focus)
        .child(dismiss_on_outside_press(None, move |window, cx| {
            dismiss.update(cx, |s, cx| s.close_menu(window, cx))
        }));
    let target = state.clone();
    if let Some(input) = current.search_input().cloned() {
        menu.capture_action(move |key: &Navigation, window, cx| {
            if input.read(cx).is_composing() {
                return;
            }
            let action = match key {
                Navigation::Up => PopupAction::Move(Step::Previous),
                Navigation::Down => PopupAction::Move(Step::Next),
                Navigation::Enter { .. } => PopupAction::Confirm,
                Navigation::Escape => PopupAction::Dismiss,
            };
            target.update(cx, |s, cx| s.command(action, window, cx));
            cx.stop_propagation();
        })
    } else {
        menu.on_key_down(move |event, window, cx| target.update(cx, |s, cx| s.type_to_select(event, window, cx)))
    }
}
