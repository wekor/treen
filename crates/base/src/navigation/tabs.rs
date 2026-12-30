//! Roving focus, activation and accessibility for both tab orientations.

use crate::{
    Pressable, Step,
    interaction::{ArrowKeys, focus_on_press, stored_focus},
};
use gpui::{prelude::FluentBuilder as _, *};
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
    let mut list = TabList::new(id);
    list.selection = selected.map(TabSelection::Index);
    let parts = list.build(items, item_id, is_disabled, window, cx);
    (parts.list, parts.tabs)
}

/// How a tab list resolves selection.
pub enum TabSelection {
    /// A display index controlled by the caller.
    Index(usize),
    /// An item ID controlled by the caller.
    Id(ElementId),
    /// Start with this index, then keep selection locally while mounted.
    Default(usize),
}

/// A notification of an activated tab, by display index.
pub type OnTabSelect = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// Unstyled tab behavior shared by all visual variants.
pub struct TabList {
    /// Stable element ID for the group.
    pub id: ElementId,
    /// Selection policy. None leaves the list unselected.
    pub selection: Option<TabSelection>,
    /// Navigation axis, also announced to assistive technology.
    pub axis: Axis,
    /// Wrap around at the ends of the list.
    pub loop_focus: bool,
    /// Activate a new target on keyboard navigation.
    pub activate_on_focus: bool,
    /// Called for pointer and keyboard activation.
    pub on_select: Option<OnTabSelect>,
}

/// A resolved tab list before the caller applies layout and styling.
pub struct TabListParts<I> {
    /// Group element that owns keyboard navigation.
    pub list: Stateful<Div>,
    /// The index of the active tab.
    pub selected: Option<usize>,
    /// The focus target to reveal, independent of manual activation.
    pub focused: Option<usize>,
    /// One unstyled control for each item in display order.
    pub tabs: I,
}

impl TabList {
    /// Create a horizontal list with manual activation and wrapping navigation.
    pub fn new(id: ElementId) -> Self {
        Self {
            id,
            selection: None,
            axis: Axis::Horizontal,
            loop_focus: true,
            activate_on_focus: false,
            on_select: None,
        }
    }

    /// Return the list, the resolved selection and a control for each item.
    pub fn build<T>(
        self,
        items: &[T],
        item_id: fn(&T) -> Option<&ElementId>,
        is_disabled: fn(&T) -> bool,
        window: &mut Window,
        cx: &mut App,
    ) -> TabListParts<impl ExactSizeIterator<Item = Pressable> + use<T>> {
        let Self {
            id,
            selection,
            axis,
            loop_focus,
            activate_on_focus,
            mut on_select,
        } = self;
        let (slots, had_focus) = focus_slots(id.clone(), items, item_id, is_disabled, window, cx);
        let selected = match selection {
            Some(TabSelection::Index(index)) => (index < slots.len()).then_some(index),
            Some(TabSelection::Id(id)) => slots.iter().position(|slot| slot.id.as_ref() == Some(&id)),
            Some(TabSelection::Default(initial)) => {
                let (selected, pick) = local_selection(&id, &slots, initial, on_select, window, cx);
                on_select = Some(pick);
                selected
            }
            None => None,
        };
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
        let (arrows, orientation) = match axis {
            Axis::Horizontal => (ArrowKeys::Horizontal, Orientation::Horizontal),
            Axis::Vertical => (ArrowKeys::Vertical, Orientation::Vertical),
        };
        let navigate = on_select.as_ref().filter(|_| activate_on_focus).cloned();
        let list = div()
            .id(id)
            .role(Role::TabList)
            .aria_orientation(orientation)
            .on_key_down(move |event, window, cx| {
                let Some(step) = arrows.step_in(event, window, crate::LayoutDirection::global(cx)) else {
                    return;
                };
                let Some(current) = keys.iter().position(|s| s.focus.is_focused(window)) else {
                    return;
                };
                window.prevent_default();
                cx.stop_propagation();
                let Some(index) = step.cycle(n, Some(current), |i| !keys[i].disabled) else {
                    return;
                };
                if !loop_focus
                    && ((step == Step::Next && index < current) || (step == Step::Previous && index > current))
                {
                    return;
                }
                if index != current {
                    keys[index].focus.focus(window, cx);
                    if let Some(select) = &navigate
                        && selected != Some(index)
                    {
                        select(&index, window, cx);
                    }
                }
            });
        // Keep the sole stop in the parent's tab order. A nested group would sort
        // after every following peer with the same tab index in GPUI.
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
                    .when_some(on_select.clone(), |tab, select| {
                        tab.on_click(move |_, window, cx| select(&index, window, cx))
                    })
            }
        });
        TabListParts {
            list,
            selected,
            focused: stop.filter(|_| had_focus),
            tabs,
        }
    }
}

fn focus_slots<T>(
    id: ElementId,
    items: &[T],
    item_id: fn(&T) -> Option<&ElementId>,
    is_disabled: fn(&T) -> bool,
    window: &mut Window,
    cx: &mut App,
) -> (Rc<Vec<Slot>>, bool) {
    window.with_global_id(id, |id, window| {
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
    })
}

// A slot's focus handle already follows its ID (or position when unkeyed).
// Reuse it so local selection survives reordering without a second key table.
fn local_selection(
    id: &ElementId,
    slots: &Rc<Vec<Slot>>,
    initial: usize,
    on_select: Option<OnTabSelect>,
    window: &mut Window,
    cx: &mut App,
) -> (Option<usize>, OnTabSelect) {
    let state = window.use_keyed_state(id.clone(), cx, |_, _| slots.get(initial).map(|slot| slot.focus.clone()));
    let selected = state
        .read(cx)
        .as_ref()
        .and_then(|focus| slots.iter().position(|slot| !slot.disabled && &slot.focus == focus))
        .or_else(|| slots.iter().position(|slot| !slot.disabled));
    let active = selected.map(|i| &slots[i].focus);
    if active != state.read(cx).as_ref() {
        state.update(cx, |value, _| *value = active.cloned());
    }
    let slots = slots.clone();
    let pick = Rc::new(move |&index: &usize, window: &mut Window, cx: &mut App| {
        let focus = &slots[index].focus;
        if state.read(cx).as_ref() != Some(focus) {
            state.update(cx, |value, cx| {
                *value = Some(focus.clone());
                cx.notify();
            });
        }
        if let Some(f) = &on_select {
            f(&index, window, cx);
        }
    });
    (selected, pick)
}

/// A named, keyboard-reachable container for the active tab's content.
pub fn tab_panel(id: ElementId, label: Option<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::TabPanel)
        .focusable()
        .tab_stop(true)
        .when_some(label, |panel, label| panel.aria_label(label))
}
