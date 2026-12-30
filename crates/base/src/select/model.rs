//! Item identity, selection, filtering and reconciliation after refresh.

use std::{
    collections::HashSet,
    hash::{BuildHasher, Hash},
};

use super::{MissingSelection, SelectEvent, SelectItem, SelectState, SelectableItem};
use crate::{ListRevision, VirtualList};
use gpui::*;

impl<T: SelectableItem> SelectState<T> {
    /// Start with an optional selection by index. Search and multiple selection are off by default.
    pub fn new(items: Vec<T>, selected: Option<usize>, cx: &App) -> Self {
        let filtered_indices = (0..items.len()).collect();
        Self {
            selected_indices: selected.filter(|&i| i < items.len()).into_iter().collect(),
            items,
            missing_selection: MissingSelection::default(),
            retained: Vec::new(),
            multiple: false,
            searchable: false,
            open: false,
            highlighted_index: None,
            typeahead: Default::default(),
            search_input: None,
            search_labels: None,
            filtered_indices,
            focus: cx.focus_handle(),
            menu_focus: cx.focus_handle(),
            list: VirtualList::uniform(),
            revision: ListRevision::default(),
        }
    }

    /// Initialize a single choice by the custom item's stable value.
    pub fn with_selected_value(items: Vec<T>, value: Option<&T::Value>, cx: &App) -> Self {
        let selected = value.and_then(|v| items.iter().position(|item| item.value() == v));
        Self::new(items, selected, cx)
    }

    /// Initialize multiple choices by value. Missing values are ignored.
    pub fn with_selected_values(items: Vec<T>, values: &[T::Value], cx: &App) -> Self {
        let mut state = Self::new(items, None, cx).multiple(true);
        state.select_values(values);
        state
    }

    /// Initialize from an indexed set of stable values, preserving menu order.
    /// Use [`Self::with_selected_values`] for keys that only implement equality.
    pub fn with_selected_set<S: BuildHasher>(items: Vec<T>, values: &HashSet<T::Value, S>, cx: &App) -> Self
    where
        T::Value: Eq + Hash,
    {
        let mut state = Self::new(items, None, cx).multiple(true);
        state.select_matching(|item| values.contains(item.value()));
        state
    }

    /// Configure how refreshes handle missing selections. Values must be unique and stable.
    pub fn missing_selection(mut self, policy: MissingSelection) -> Self {
        self.missing_selection = policy;
        self
    }

    /// When enabled, each click toggles an item and keeps the menu open.
    /// The default single selection closes the menu on confirmation.
    /// Switching back to single selection keeps the first value in menu order.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self.limit_selection();
        self
    }

    /// Preselect valid, distinct indices in menu order. Call `.multiple(true)`
    /// first to keep more than the first matching item.
    pub fn selected_indices(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
        let n = self.items.len();
        self.selected_indices = indices.into_iter().filter(|&i| i < n).collect();
        self.selected_indices.sort_unstable();
        self.selected_indices.dedup();
        self.limit_selection();
        self
    }

    fn limit_selection(&mut self) {
        if !self.multiple {
            self.selected_indices.truncate(1);
            // Missing selections follow visible and filtered menu items.
            self.retained.truncate(usize::from(self.selected_indices.is_empty()));
        }
    }

    /// Show a search field above the options. Defaults to `false`.
    /// Typing only filters the menu. The page receives a value when the user selects an item.
    /// Search keys are reused until [`Self::set_items`]. Replace the rows when labels change.
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    /// Refresh options without emitting a user change. Preserve the query, scroll offset and
    /// any existing highlight by value. A closed menu does not create an initial highlight.
    pub fn set_items(&mut self, items: Vec<T>, _: &mut Window, cx: &mut Context<Self>) {
        let old_row = self.highlighted_row();
        let previous = std::mem::replace(&mut self.items, items);
        let missing = self.remap_selection(&previous);
        match self.missing_selection {
            MissingSelection::Clear => {}
            MissingSelection::Retain => self.retained = missing,
            MissingSelection::KeepInMenu => {
                let start = self.items.len();
                self.items.extend(missing);
                self.selected_indices.extend(start..self.items.len());
            }
        }
        self.typeahead.clear();
        self.search_labels = None;
        self.rebuild_filter(previous.len(), cx);
        if self.open || self.highlighted_index.is_some() {
            self.restore_highlight(&previous, old_row);
        }
        cx.notify();
    }

    fn restore_highlight(&mut self, previous: &[T], old_row: Option<usize>) {
        let matched_row = self.highlighted_index.and_then(|index| {
            let value = previous[index].value();
            if self.items.get(index).is_some_and(|item| item.value() == value) {
                return self.highlighted_row();
            }
            self.filtered_indices
                .iter()
                .position(|&i| self.items[i].value() == value)
        });
        let row = matched_row.unwrap_or_else(|| {
            old_row
                .unwrap_or_default()
                .min(self.filtered_indices.len().saturating_sub(1))
        });
        self.highlighted_index = self.filtered_indices.get(row).copied();
        if self.open && self.highlighted_index.is_some() && old_row != Some(row) {
            self.list.reveal(row);
        }
    }

    // Restore menu order and return any missing selections in their previous order.
    fn remap_selection(&mut self, previous: &[T]) -> Vec<T> {
        let items = &self.items;
        let stable = |i: usize| items.get(i).is_some_and(|item| item.value() == previous[i].value());
        let moved = self.selected_indices.iter().filter(|&&i| !stable(i)).count() + self.retained.len();
        if moved == 0 {
            return Vec::new();
        }

        // Only a bulk lookup borrows the old filter's storage for a different order.
        let by_value = refresh_index(items, &mut self.filtered_indices, moved);
        let find = |value: &T::Value| {
            let Some(rows) = by_value else {
                return items.iter().position(|item| item.value() == value);
            };
            let key = text_key(value);
            rows.binary_search_by(|&i| text_key(items[i].value()).cmp(&key))
                .ok()
                .map(|at| rows[at])
        };
        let mut missing = Vec::new();
        self.selected_indices.retain_mut(|index| {
            if stable(*index) {
                return true;
            }
            let old = &previous[*index];
            if let Some(row) = find(old.value()) {
                *index = row;
                return true;
            }
            if self.missing_selection != MissingSelection::Clear {
                missing.push(old.clone());
            }
            false
        });
        for old in self.retained.drain(..) {
            if let Some(row) = find(old.value()) {
                self.selected_indices.push(row);
            } else {
                missing.push(old);
            }
        }
        if by_value.is_some() {
            self.filtered_indices.clear();
        }
        self.selected_indices.sort_unstable();
        missing
    }

    /// Select by original index. Passing `None` or an invalid index clears the selection.
    pub fn set_selected_index(&mut self, ix: Option<usize>, _: &mut Window, cx: &mut Context<Self>) {
        self.retained.clear();
        self.selected_indices = ix.filter(|&i| i < self.items.len()).into_iter().collect();
        cx.notify();
    }

    /// Select the first match, clearing the selection if the value is absent.
    pub fn set_selected_value(&mut self, value: &T::Value, _: &mut Window, cx: &mut Context<Self>) {
        self.retained.clear();
        self.selected_indices = self
            .items
            .iter()
            .position(|it| it.value() == value)
            .into_iter()
            .collect();
        cx.notify();
    }

    /// Select matching values in menu order, keeping only the first in single mode.
    /// As with other programmatic updates, no user event is emitted.
    pub fn set_selected_values(&mut self, values: &[T::Value], _: &mut Window, cx: &mut Context<Self>) {
        self.retained.retain(|item| values.contains(item.value()));
        self.select_values(values);
        cx.notify();
    }

    /// Apply an indexed set without emitting a user event. Single mode takes the first menu match.
    pub fn set_selected_set<S: BuildHasher>(&mut self, values: &HashSet<T::Value, S>, cx: &mut Context<Self>)
    where
        T::Value: Eq + Hash,
    {
        self.retained.retain(|item| values.contains(item.value()));
        self.select_matching(|item| values.contains(item.value()));
        cx.notify();
    }

    fn select_values(&mut self, values: &[T::Value]) {
        self.select_matching(|item| values.contains(item.value()));
    }

    fn select_matching(&mut self, matches: impl Fn(&T) -> bool) {
        self.selected_indices.clear();
        let limit = if self.multiple { self.items.len() } else { 1 };
        self.selected_indices.extend(
            self.items
                .iter()
                .enumerate()
                .filter_map(|(i, item)| matches(item).then_some(i))
                .take(limit),
        );
        self.limit_selection();
    }

    /// Visible and hidden selections in menu order, followed by retained missing items.
    pub fn selected_items(&self) -> impl Iterator<Item = &T> {
        self.selected_indices
            .iter()
            .map(|&i| &self.items[i])
            .chain(&self.retained)
    }

    /// First selected menu index, even if filtered out. Retained missing items have no index.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_indices.first().copied()
    }

    /// Borrow the first selected value. Use [`Self::selected_values`] for the full selection.
    pub fn selected_value(&self) -> Option<&T::Value> {
        self.selected_items().next().map(SelectableItem::value)
    }

    /// Menu order, including hidden items, followed by any retained missing values.
    pub fn selected_values(&self) -> Vec<T::Value> {
        self.selected_items().map(|item| item.value().clone()).collect()
    }

    fn rebuild_filter(&mut self, previous_len: usize, cx: &App) {
        let query = self
            .search_input()
            .map(|s| s.read(cx).value().trim().to_lowercase())
            .unwrap_or_default();
        self.revision.advance();
        if query.is_empty() {
            // A complete filter is always 0..previous_len, even after a reorder.
            if self.filtered_indices.len() != previous_len {
                self.filtered_indices.clear();
            }
            self.filtered_indices.truncate(self.items.len());
            self.filtered_indices
                .extend(self.filtered_indices.len()..self.items.len());
        } else {
            self.filtered_indices.clear();
            let labels = self
                .search_labels
                .get_or_insert_with(|| self.items.iter().map(|item| item.label().to_lowercase()).collect());
            self.filtered_indices.extend(
                labels
                    .iter()
                    .enumerate()
                    .filter_map(|(index, label)| label.contains(&query).then_some(index)),
            );
        }
    }

    /// Only a new search starts from the first matching row.
    pub(super) fn filter(&mut self, cx: &mut Context<Self>) {
        self.rebuild_filter(self.items.len(), cx);
        if !self.filtered_indices.is_empty() {
            self.list.scroll_to_top();
        }
        self.highlighted_index = self.filtered_indices.first().copied();
        cx.notify();
    }

    pub(super) fn pick(&mut self, ix: usize, revision: ListRevision, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open || self.revision != revision || self.filtered_indices.binary_search(&ix).is_err() {
            return;
        }
        if self.multiple {
            match self.selected_indices.binary_search(&ix) {
                Ok(at) => {
                    self.selected_indices.remove(at);
                }
                Err(at) => self.selected_indices.insert(at, ix),
            }
            cx.emit(SelectEvent::Change(self.selected_values()));
            cx.notify();
            return;
        }
        self.retained.clear();
        self.selected_indices.clear();
        self.selected_indices.push(ix);
        self.close_menu(window, cx);
        cx.emit(SelectEvent::Confirm(self.items[ix].value().clone()));
    }

    pub(super) fn highlighted_row(&self) -> Option<usize> {
        self.highlighted_index
            .and_then(|index| self.filtered_indices.binary_search(&index).ok())
    }
}

// Built-in values are text. Custom keys only promise PartialEq, so keep a
// direct equality lookup for them and for small numbers of moved selections.
fn refresh_index<'a, T: SelectableItem>(items: &[T], rows: &'a mut Vec<usize>, searches: usize) -> Option<&'a [usize]> {
    // With 10,000 shuffled SharedString rows, scanning still wins at 80 lookups.
    // At 100 the index pays for its sort, including when the menu is unsorted.
    const MIN_INDEXED_LOOKUPS: usize = 100;
    if searches < MIN_INDEXED_LOOKUPS || text_key(items.first()?.value()).is_none() {
        return None;
    }
    rows.clear();
    rows.extend(0..items.len());
    rows.sort_unstable_by_key(|&i| text_key(items[i].value()));
    Some(rows)
}

fn text_key(value: &dyn std::any::Any) -> Option<&str> {
    value
        .downcast_ref::<SharedString>()
        .map(SharedString::as_str)
        .or_else(|| value.downcast_ref::<&'static str>().copied())
        .or_else(|| value.downcast_ref::<String>().map(String::as_str))
}

impl SelectState<SelectItem> {
    /// Start a single selection by value. Use `None` for an empty field.
    /// Missing values leave the field empty. Search is off by default.
    pub fn with_value(options: Vec<SelectItem>, value: Option<&str>, cx: &App) -> Self {
        let selected = value.and_then(|value| options.iter().position(|item| item.value.as_ref() == value));
        Self::new(options, selected, cx)
    }

    /// Start a multiple selection by value. Use `&[]` to start with no selections.
    /// This enables [`Self::multiple`] even when the initial list is empty.
    ///
    /// ```no_run
    /// use gpui::{Context, Entity, SharedString};
    /// use treen_base::select::{SelectItem, SelectState};
    ///
    /// struct Page { selected: Vec<SharedString> }
    ///
    /// fn select(cx: &mut Context<Page>) -> Entity<SelectState> {
    ///     let options = vec![SelectItem::new("a", "Alpha"), SelectItem::new("b", "Beta")];
    ///     SelectState::with_values(options, &["a"], cx)
    ///         .on_change(cx, |page, values, cx| {
    ///             page.selected = values.to_vec();
    ///             cx.notify();
    ///         })
    /// }
    /// ```
    pub fn with_values(options: Vec<SelectItem>, values: &[&str], cx: &App) -> Self {
        let mut state = Self::new(options, None, cx).multiple(true);
        match values {
            [] => {}
            [value] => state.select_matching(|item| item.value.as_ref() == *value),
            _ => {
                let keys: HashSet<_> = values.iter().copied().collect();
                state.select_matching(|item| keys.contains(item.value.as_ref()));
            }
        }
        state
    }
}
