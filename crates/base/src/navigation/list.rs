use super::{Entry, NavigationItem};
use crate::{
    Pressable,
    interaction::{FocusTarget, stored_focus, vertical_navigation},
};
use gpui::*;

/// A navigation destination or custom content outside the arrow-key sequence.
pub enum NavigationRow<T, C> {
    /// A keyboard-navigable item.
    Item(T),
    /// A heading, custom control or other non-destination.
    Other(C),
}

struct FocusedRow(usize);

/// Bind each destination to its own button. The renderer for other content
/// receives its row index and the focused index, both counting all children.
pub fn navigation_list<T: AsRef<NavigationItem>, C>(
    id: ElementId,
    scroll: &ScrollHandle,
    rows: Vec<NavigationRow<T, C>>,
    window: &mut Window,
    cx: &mut App,
    mut button: impl FnMut(T, &App) -> Pressable,
    other: impl FnMut(usize, C, Option<usize>, &App) -> AnyElement,
) -> Stateful<Div> {
    let mut list = List::new(rows.len());
    window.with_id(id.clone(), |window| {
        for row in rows {
            match row {
                NavigationRow::Item(view) => {
                    let focus = stored_focus(&view.as_ref().id, window, cx);
                    list.push(view, focus, window);
                }
                NavigationRow::Other(content) => list.rows.push(NavigationRow::Other(content)),
            }
        }
    });
    let (root, rows) = list.render(id, scroll, window, cx, |view, _, _| button(view, cx), other);
    root.children(rows)
}

// Keep scroll indices in the mixed list and arrow-key indices in the dense target list.
pub(super) struct List<T, C> {
    pub rows: Vec<NavigationRow<(T, usize), C>>,
    pub targets: Vec<FocusTarget>,
    pub entry: Entry,
}

impl<T: AsRef<NavigationItem>, C> List<T, C> {
    pub fn new(capacity: usize) -> Self {
        Self {
            rows: Vec::with_capacity(capacity),
            targets: Vec::with_capacity(capacity),
            entry: Entry::default(),
        }
    }

    pub fn push(&mut self, view: T, focus: FocusHandle, window: &Window) {
        let target = self.targets.len();
        self.entry
            .visit(self.rows.len(), view.as_ref(), focus.is_focused(window));
        self.targets.push(FocusTarget {
            index: self.rows.len(),
            focus,
            disabled: view.as_ref().disabled,
        });
        self.rows.push(NavigationRow::Item((view, target)));
    }

    pub fn render(
        self,
        id: ElementId,
        scroll: &ScrollHandle,
        window: &mut Window,
        cx: &App,
        mut button: impl FnMut(T, usize, &[FocusTarget]) -> Pressable,
        mut other: impl FnMut(usize, C, Option<usize>, &App) -> AnyElement,
    ) -> (Stateful<Div>, Vec<AnyElement>) {
        // Reveal on entry or reorder, never just because a focused list redraws.
        if let Some(index) = self.entry.focused {
            window.with_global_id(id.clone(), |scope, window| {
                window.with_element_state(scope, |last: Option<FocusedRow>, _| {
                    if last.is_none_or(|last| last.0 != index) {
                        scroll.scroll_to_item(index);
                    }
                    ((), FocusedRow(index))
                });
            });
        }
        let stop = self.entry.tab_stop();
        let mut root = div().id(id).track_scroll(scroll);
        let rows = self
            .rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| match row {
                NavigationRow::Item((item, i)) => button(item, i, &self.targets)
                    .track_focus(&self.targets[i].focus)
                    .tab_stop(stop == Some(index))
                    .into_any_element(),
                NavigationRow::Other(content) => other(index, content, self.entry.focused, cx),
            })
            .collect();
        if !self.targets.is_empty() {
            let scroll = scroll.clone();
            root = vertical_navigation(root, self.targets, move |index| scroll.scroll_to_item(index));
        }
        (root, rows)
    }
}
