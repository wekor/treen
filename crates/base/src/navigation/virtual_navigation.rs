use super::{Entry, NavigationItem};
use crate::interaction::{FocusTarget, vertical_navigation};
use crate::{Pressable, VirtualList};
use gpui::*;
use std::{collections::HashMap, rc::Rc};

// Share an immutable snapshot with the row renderer. Reconcile stable IDs only
// when the host replaces the snapshot, never on a scroll or animation frame.
struct Viewport<T> {
    items: Rc<[T]>,
    targets: Rc<[FocusTarget]>,
    entry: FocusHandle,
    candidates: Entry,
    focused: Option<usize>,
    list: ListState,
    viewport: VirtualList,
    height: Pixels,
}

impl<T: AsRef<NavigationItem> + 'static> Viewport<T> {
    fn new(height: Pixels, cx: &App) -> Self {
        let list = ListState::new(0, ListAlignment::Top, Pixels::ZERO);
        Self {
            items: Rc::from([]),
            targets: Rc::from([]),
            entry: cx.focus_handle().tab_stop(true),
            candidates: Entry::default(),
            focused: None,
            viewport: VirtualList::with_state(list.clone(), height),
            list,
            height,
        }
    }

    fn sync(&mut self, items: Rc<[T]>, height: Pixels, cx: &App) {
        if !Rc::ptr_eq(&items, &self.items) {
            self.reconcile_items(items, cx);
        } else if height == self.height {
            return;
        }
        // GPUI only fills missing height hints. Replace the rows with their
        // existing focus handles so a pending key press survives a resize.
        if self.height != height {
            self.height = height;
            self.viewport = VirtualList::with_state(self.list.clone(), height);
        }
        let anchor = self.list.logical_scroll_top();
        self.list.splice_focusable(
            0..self.list.item_count(),
            self.targets.iter().map(|target| Some(target.focus.clone())),
        );
        self.list.clone().with_uniform_item_height(height);
        self.list.scroll_to(anchor);
    }

    fn reconcile_items(&mut self, items: Rc<[T]>, cx: &App) {
        let mut previous: HashMap<_, _> = self
            .items
            .iter()
            .zip(self.targets.iter())
            .map(|(item, target)| (&item.as_ref().id, &target.focus))
            .collect();
        let mut entry = Entry::default();
        let targets: Rc<[FocusTarget]> = items
            .iter()
            .enumerate()
            .map(|(index, view)| {
                let item = view.as_ref();
                let focus = previous.remove(&item.id).cloned().unwrap_or_else(|| cx.focus_handle());
                entry.visit(index, item, false);
                FocusTarget {
                    index,
                    focus,
                    disabled: item.disabled,
                }
            })
            .collect();
        self.items = items;
        self.targets = targets;
        self.candidates = entry;
    }

    fn tab_stop(&self, active: Option<usize>) -> Option<usize> {
        match active {
            None => self.candidates.tab_stop(),
            Some(index) => self
                .targets
                .get(index)
                .filter(|t| !t.disabled)
                .map(|t| t.index)
                .or(self.candidates.first),
        }
    }

    fn sync_focus(&mut self, active: Option<usize>, window: &mut Window, cx: &mut App) {
        // Tab can enter even when the active page is off screen.
        if self.entry.is_focused(window)
            && let Some(index) = self.tab_stop(active)
        {
            self.targets[index].focus.focus(window, cx);
        }
        let focused = self.targets.iter().position(|t| t.focus.is_focused(window));
        if let Some(index) = focused
            && self.focused != focused
        {
            self.list.scroll_to_reveal_item(index);
        }
        self.focused = focused;
    }

    fn render(
        &self,
        id: ElementId,
        active: Option<usize>,
        button: impl Fn(&T, bool, &App) -> Pressable + 'static,
    ) -> Stateful<Div> {
        let items = self.items.clone();
        let rows = self.targets.clone();
        let focused = self.focused;
        let mut root = self.viewport.render(id, items.len(), move |index, _, cx| {
            let item = &items[index];
            let selected = active.map_or_else(|| item.as_ref().active, |i| i == index);
            button(item, selected, cx)
                .track_focus(&rows[index].focus)
                .tab_stop(focused == Some(index))
                .aria_position_in_set(index + 1)
                .aria_size_of_set(items.len())
        });
        if focused.is_none() && self.candidates.first.is_some() {
            root = root.track_focus(&self.entry);
        }
        let scroll = self.list.clone();
        vertical_navigation(root, self.targets.clone(), move |index| {
            scroll.scroll_to_reveal_item(index)
        })
    }
}

/// Render equal-height destinations from a snapshot shared across redraws.
/// An explicit active index overrides the flags in the snapshot. The row
/// callback receives the resolved active state. Only visible rows and the
/// focused row are built. The returned list state drives the scrollbar.
pub fn virtual_navigation<T: AsRef<NavigationItem> + 'static>(
    id: ElementId,
    items: Rc<[T]>,
    active: Option<usize>,
    height: Pixels,
    window: &mut Window,
    cx: &mut App,
    button: impl Fn(&T, bool, &App) -> Pressable + 'static,
) -> (Stateful<Div>, ListState) {
    window.with_global_id(id.clone(), |scope, window| {
        window.with_element_state(scope, |prev: Option<Viewport<T>>, window| {
            let mut view = prev.unwrap_or_else(|| Viewport::new(height, cx));
            view.sync(items, height, cx);
            view.sync_focus(active, window, cx);
            let root = view.render(id, active, button);
            ((root, view.list.clone()), view)
        })
    })
}
