//! Controlled, independently focusable disclosures with optional single expansion.

use super::disclosure;
use crate::{
    OnToggle, Pressable,
    interaction::{FocusTarget, vertical_navigation},
};
use gpui::*;
use std::rc::Rc;

/// Expansion and input policy for a group of disclosures.
#[derive(Clone, Copy, Default)]
pub struct AccordionOptions {
    /// Permit several open panels.
    pub multiple: bool,
    /// Keep at least one panel open when an enabled item is available.
    pub required: bool,
    /// Disable all headers without changing their panels.
    pub disabled: bool,
}

impl From<bool> for AccordionOptions {
    fn from(multiple: bool) -> Self {
        Self {
            multiple,
            ..Self::default()
        }
    }
}

/// One header in visual order.
pub struct AccordionEntry {
    /// A stable key unique within this group.
    pub key: SharedString,
    /// Whether the host wants this panel open.
    pub open: bool,
    /// Exclude this trigger from activation and keyboard traversal.
    pub disabled: bool,
}

/// Receive the keys of the proposed expanded panels.
pub type OnAccordionChange = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

// Capture only the open keys. In multiple mode insert a new key in visual
// order, even when the host has reordered the items since the last toggle.
fn listener(change: OnAccordionChange, key: SharedString, open: Option<Rc<[SharedString]>>, before: usize) -> OnToggle {
    Rc::new(move |&show, w, cx| {
        let Some(open) = &open else {
            change(if show { std::slice::from_ref(&key) } else { &[] }, w, cx);
            return;
        };
        let mut next = open.to_vec();
        if show {
            next.insert(before, key.clone());
        } else {
            next.remove(before);
        }
        change(&next, w, cx);
    })
}

type Section = (Pressable, Option<Stateful<Div>>);

/// Build one disclosure per entry. All enabled headers are Tab stops. Up, Down,
/// Home and End move between headers without intercepting keys from panel content.
/// In single mode only the first open entry in visual order is shown.
pub fn accordion<T>(
    id: ElementId,
    items: &[T],
    entry: fn(&T) -> &AccordionEntry,
    options: impl Into<AccordionOptions>,
    change: Option<OnAccordionChange>,
    window: &mut Window,
    cx: &mut App,
) -> (Stateful<Div>, std::vec::IntoIter<Section>) {
    let options = options.into();
    let items = items.iter().map(entry);
    let fallback = if options.required && !items.clone().any(|item| item.open) {
        items.clone().position(|item| !item.disabled)
    } else {
        None
    };
    let expanded = |i: usize, item: &AccordionEntry| item.open || fallback == Some(i);
    let open = options.multiple.then(|| {
        items
            .clone()
            .enumerate()
            .filter(|(i, item)| expanded(*i, item))
            .map(|(_, item)| item.key.clone())
            .collect::<Rc<[_]>>()
    });
    let mut expanded_count = 0;
    let mut targets = Vec::with_capacity(items.len());
    let sections = window.with_id(id.clone(), |window| {
        items
            .enumerate()
            .map(|(index, item)| {
                let expanded = expanded(index, item) && (options.multiple || expanded_count == 0);
                let disabled = options.disabled || item.disabled;
                let locked = expanded && options.required && open.as_ref().is_none_or(|keys| keys.len() == 1);
                let toggle = change
                    .as_ref()
                    .filter(|_| !disabled && !locked)
                    .map(|f| listener(f.clone(), item.key.clone(), open.clone(), expanded_count));
                expanded_count += usize::from(expanded);
                let (mut trigger, panel) = disclosure(item.key.clone().into(), expanded, disabled, toggle, window, cx);
                if locked {
                    trigger = trigger.a11y_synthetic_children(|tree| tree.parent_node().set_disabled());
                }
                targets.push(FocusTarget {
                    index,
                    focus: trigger.focus_handle(window, cx).clone(),
                    disabled,
                });
                (trigger, panel)
            })
            .collect::<Vec<_>>()
    });
    let root = vertical_navigation(div().id(id).role(Role::Group), targets, |_| {});
    (root, sections.into_iter())
}
