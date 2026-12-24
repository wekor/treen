//! Controlled radio buttons. A group resolves focus and keyboard navigation from the
//! options supplied for this frame, before GPUI lays out the first child.

use crate::{
    OnToggle, Pressable,
    interaction::{ArrowKeys, stored_focus},
};
use gpui::*;
use std::rc::Rc;

/// One choice, identified independently of its position in the group.
#[derive(Clone)]
pub struct RadioOption {
    /// A stable ID unique among siblings.
    pub id: ElementId,
    /// Whether the owner has selected this choice.
    pub checked: bool,
    /// Whether to skip this choice during activation and navigation.
    pub disabled: bool,
    /// Request selection. Activating a radio never proposes `false`.
    pub on_select: Option<OnToggle>,
}

impl RadioOption {
    fn select(&self, window: &mut Window, cx: &mut App) {
        if !self.checked
            && !self.disabled
            && let Some(change) = &self.on_select
        {
            change(&true, window, cx);
        }
    }

    /// A standalone radio. Inside a group use the controls returned by [`radio_group`].
    pub fn control(&self) -> Pressable {
        let control = Pressable::new(self.id.clone())
            .role(Role::RadioButton)
            .aria_toggled(self.checked.into())
            .aria_selected(self.checked)
            .disabled(self.disabled)
            .stop_click_propagation();
        let Some(change) = self.on_select.clone() else {
            return control;
        };
        let checked = self.checked;
        control.on_click(move |_, window, cx| {
            if !checked {
                change(&true, window, cx);
            }
        })
    }
}

/// A single Tab stop with arrow-key selection. All four arrows work in either
/// orientation. Focus follows the option ID across insertion and reordering.
/// Render the returned controls in order as children of the group.
pub fn radio_group<T>(
    id: ElementId,
    axis: Axis,
    items: &[T],
    option: fn(&T) -> &RadioOption,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, impl ExactSizeIterator<Item = Pressable> + use<T>) {
    let entries = window.with_global_id(id.clone(), |_, window| {
        items
            .iter()
            .map(|item| {
                let choice = option(item);
                let focus = stored_focus(&choice.id, window, cx);
                (choice.clone(), focus)
            })
            .collect::<Vec<_>>()
    });
    let entries = Rc::new(entries);
    let count = entries.len();
    let stop = entries
        .iter()
        .position(|(r, f)| !r.disabled && f.is_focused(window))
        .or_else(|| entries.iter().position(|(r, _)| !r.disabled && r.checked))
        .or_else(|| entries.iter().position(|(r, _)| !r.disabled));
    if let Some(index) = stop {
        crate::field::register_focus(&entries[index].1);
    }
    let keys = entries.clone();
    let group = div()
        .id(id)
        .role(Role::RadioGroup)
        .aria_orientation(match axis {
            Axis::Horizontal => Orientation::Horizontal,
            Axis::Vertical => Orientation::Vertical,
        })
        .on_key_down(move |event, window, cx| {
            let Some(step) = ArrowKeys::Both.step_in(event, window, crate::LayoutDirection::global(cx)) else {
                return;
            };
            let Some(current) = keys.iter().position(|(_, f)| f.is_focused(window)) else {
                return;
            };
            let Some(next) = step.cycle(count, Some(current), |i| !keys[i].0.disabled) else {
                return;
            };
            window.prevent_default();
            cx.stop_propagation();
            let (option, focus) = &keys[next];
            focus.focus(window, cx);
            option.select(window, cx);
        });
    let controls = (0..count).map(move |index| {
        let (option, focus) = &entries[index];
        option
            .control()
            .aria_position_in_set(index + 1)
            .aria_size_of_set(count)
            .track_focus(focus)
            .tab_stop(stop == Some(index))
    });
    (group, controls)
}
