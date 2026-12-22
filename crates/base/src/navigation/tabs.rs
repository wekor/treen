//! Horizontal, manually activated tabs. Selection is controlled by the caller.

use crate::{
    Pressable,
    interaction::{ArrowKeys, focus_on_press, stored_focus},
};
use gpui::*;
use std::rc::Rc;

#[derive(Clone)]
struct Slot {
    id: Option<ElementId>,
    focus: FocusHandle,
    disabled: bool,
}

/// Build a tab list and one unstyled tab per disabled flag, in display order.
/// There is one Tab stop, preferring the focused tab, then the selected tab, then the first enabled tab.
/// Arrows, Home and End move focus. Use GPUI's on_click on each returned control to commit selection.
pub fn tab_list<T>(
    id: ElementId,
    selected: Option<usize>,
    items: &[T],
    is_disabled: fn(&T) -> bool,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, impl ExactSizeIterator<Item = Pressable> + use<T>) {
    tab_list_with_ids(id, selected, items, |_| None, is_disabled, window, cx)
}

/// Like [`tab_list`], with optional stable identities for tabs that can move.
/// The ID must be unique in this list. Unkeyed tabs retain positional identity.
pub fn tab_list_with_ids<T>(
    id: ElementId,
    selected: Option<usize>,
    items: &[T],
    item_id: fn(&T) -> Option<&ElementId>,
    is_disabled: fn(&T) -> bool,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, impl ExactSizeIterator<Item = Pressable> + use<T>) {
    let (slots, had_focus) = window.with_global_id(id.clone(), |id, window| {
        window.with_element_state(id, |previous: Option<Rc<Vec<Slot>>>, window| {
            let mut slots = previous.unwrap_or_default();
            let had_focus = slots.iter().any(|s| s.focus.is_focused(window));
            // Share unchanged slots with the previous frame's key listener.
            if slots.len() > items.len() {
                Rc::make_mut(&mut slots).truncate(items.len());
            }
            for (index, item) in items.iter().enumerate() {
                let key = item_id(item);
                let disabled = is_disabled(item);
                let old = slots.get(index);
                // GPUI owns keyed focus, just as it does for navigation and radio groups.
                let keyed = key.map(|key| stored_focus(key, window, cx));
                if let Some(slot) = old
                    && slot.id.as_ref() == key
                {
                    if slot.disabled != disabled {
                        Rc::make_mut(&mut slots)[index].disabled = disabled;
                    }
                    continue;
                }
                let slot = Slot {
                    id: key.cloned(),
                    focus: keyed.unwrap_or_else(|| cx.focus_handle()),
                    disabled,
                };
                let slots = Rc::make_mut(&mut slots);
                if index == slots.len() {
                    slots.push(slot);
                } else {
                    slots[index] = slot;
                }
            }
            ((slots.clone(), had_focus), slots)
        })
    });
    let n = slots.len();
    let enabled = |&i: &usize| slots.get(i).is_some_and(|s| !s.disabled);
    let stop = slots
        .iter()
        .position(|s| !s.disabled && s.focus.is_focused(window))
        .or_else(|| selected.filter(enabled))
        .or_else(|| (0..n).find(enabled));

    if had_focus
        && let Some(index) = stop
        && !slots[index].focus.is_focused(window)
    {
        slots[index].focus.focus(window, cx);
    }

    let keys = slots.clone();
    // Keep the sole stop in the parent's tab order. A nested group would sort
    // after every following peer with the same tab index in GPUI.
    let list = div()
        .id(id)
        .role(Role::TabList)
        .aria_orientation(Orientation::Horizontal)
        .on_key_down(move |event, window, cx| {
            let Some(step) = ArrowKeys::Horizontal.step_in(event, window, crate::LayoutDirection::global(cx)) else {
                return;
            };
            let Some(current) = keys.iter().position(|s| s.focus.is_focused(window)) else {
                return;
            };
            if let Some(index) = step.cycle(n, Some(current), |i| !keys[i].disabled) {
                keys[index].focus.focus(window, cx);
                window.prevent_default();
                cx.stop_propagation();
            }
        });
    let tabs = (0..n).map(move |index| {
        let slot = &slots[index];
        let tab = Pressable::new(slot.id.clone().unwrap_or_else(|| ("tab", index).into()))
            .role(Role::Tab)
            .aria_selected(selected == Some(index))
            .aria_position_in_set(index + 1)
            .aria_size_of_set(n)
            .track_focus(&slot.focus)
            .tab_stop(stop == Some(index))
            .disabled(slot.disabled);
        if slot.disabled {
            tab
        } else {
            tab.on_mouse_down(MouseButton::Left, focus_on_press(slot.focus.clone()))
        }
    });
    (list, tabs)
}
