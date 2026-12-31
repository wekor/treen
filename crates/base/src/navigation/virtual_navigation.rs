use super::{Entry, NavigationItem};
use crate::interaction::{FocusTarget, vertical_navigation};
use crate::{Pressable, VirtualList};
use gpui::*;
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

// Share an immutable snapshot with the row renderer. Reconcile stable IDs only
// when the host replaces the snapshot, never on a scroll or animation frame.
struct Viewport<T> {
    items: Rc<[T]>,
    targets: Rc<[FocusTarget]>,
    entry: FocusHandle,
    candidates: Entry,
    // A focused child keeps its row mounted, but only direct row focus owns the tab stop.
    owner: Option<usize>,
    focused: Option<usize>,
    registered: HashSet<usize>,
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
            owner: None,
            focused: None,
            registered: HashSet::new(),
            viewport: VirtualList::with_state(list.clone(), height),
            list,
            height,
        }
    }

    fn sync(&mut self, items: Rc<[T]>, active: Option<usize>, height: Pixels, window: &mut Window, cx: &mut App) {
        let replaced = !Rc::ptr_eq(&items, &self.items);
        let reset = replaced || self.height != height;
        if replaced {
            self.reconcile_items(items, cx);
        }
        if self.height != height {
            self.height = height;
            self.viewport = VirtualList::with_state(self.list.clone(), height);
        }

        // Tab can enter even when the active page is off screen.
        if self.entry.is_focused(window)
            && let Some(index) = self.tab_stop(active)
        {
            self.targets[index].focus.focus(window, cx);
        }
        let owner = window.focused(cx).and_then(|focus| self.focus_owner(&focus, window));
        let focused = owner.filter(|&i| self.targets[i].focus.is_focused(window));
        if !reset && owner == self.owner && focused == self.focused {
            return;
        }
        self.owner = owner;
        if reset {
            self.reset_rows(owner);
        }
        if let Some(index) = focused
            && self.focused != focused
        {
            self.list.scroll_to_reveal_item(index);
        }
        if let Some(index) = owner
            && self.registered.insert(index)
        {
            self.register_row(index, focused.is_some());
        }
        if self.focused.is_some() != focused.is_some() {
            self.entry = self.entry.clone().tab_stop(focused.is_none());
        }
        self.focused = focused;
    }

    fn focus_owner(&self, focus: &FocusHandle, window: &Window) -> Option<usize> {
        // Reuse a confirmed owner. A child focused before its first layout
        // only appears in the dispatch tree on the following frame.
        if let Some(index) = self.owner
            && let Some(row) = self.targets.get(index)
            && row.focus.contains(focus, window)
        {
            return Some(index);
        }
        // A keyboard jump can target a row missing from the previous frame.
        let rendered = focus.is_rendered(window);
        if rendered && !self.entry.contains(focus, window) {
            return None;
        }
        let direct = self.targets.iter().position(|row| row.focus == *focus);
        if direct.is_some() || !rendered {
            return direct;
        }
        self.targets.iter().position(|row| row.focus.contains(focus, window))
    }

    fn register_row(&self, index: usize, revealed: bool) {
        // GPUI looks for off-screen focus among all registered handles. Only register
        // a row on its first visit. Splicing clears the measurement and can move the anchor.
        let anchor = self.list.logical_scroll_top();
        let visible = revealed
            || self
                .list
                .bounds_for_item(index)
                .is_some_and(|bounds| bounds.intersects(&self.list.viewport_bounds()));
        self.list
            .splice_focusable(index..index + 1, [Some(self.targets[index].focus.clone())]);
        if !visible {
            // A child can receive focus and scroll out before the very next layout.
            self.list.clone().with_uniform_item_height(self.height);
        }
        self.list.scroll_to(anchor);
    }

    fn reset_rows(&mut self, owner: Option<usize>) {
        // Only the current owner needs to survive a new snapshot or row height.
        self.registered = HashSet::new();
        let anchor = self.list.logical_scroll_top();
        if let Some(index) = owner {
            self.registered.insert(index);
            self.list.splice_focusable(
                0..self.list.item_count(),
                self.targets.iter().map(|t| (t.index == index).then(|| t.focus.clone())),
            );
            self.list.clone().with_uniform_item_height(self.height);
        } else {
            self.list.reset_with_uniform_height(self.targets.len(), self.height);
        }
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
        if self.candidates.first.is_some() {
            // Keep the parent in the dispatch tree even when a row owns the tab stop.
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
    let (root, list, _) = virtual_navigation_view(id, items, active, height, window, cx, button);
    (root, list)
}

/// Like [`virtual_navigation`], with the viewport for scroll requests that must
/// resolve against this frame's bounds, including the first layout.
pub fn virtual_navigation_view<T: AsRef<NavigationItem> + 'static>(
    id: ElementId,
    items: Rc<[T]>,
    active: Option<usize>,
    height: Pixels,
    window: &mut Window,
    cx: &mut App,
    button: impl Fn(&T, bool, &App) -> Pressable + 'static,
) -> (Stateful<Div>, ListState, VirtualList) {
    window.with_global_id(id.clone(), |scope, window| {
        window.with_element_state(scope, |prev: Option<Viewport<T>>, window| {
            let mut view = prev.unwrap_or_else(|| Viewport::new(height, cx));
            view.sync(items, active, height, window, cx);
            let root = view.render(id, active, button);
            ((root, view.list.clone(), view.viewport.clone()), view)
        })
    })
}
