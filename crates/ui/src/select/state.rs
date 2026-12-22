//! Selection, filtering, focus and event delivery for a single field.

use std::{
    collections::HashSet,
    hash::{BuildHasher, Hash},
};

use gpui::*;
use treen_base::{PopupAction, Step, VirtualList};

use super::{MissingSelection, SelectEvent, SelectItem, SelectState, SelectableItem};
use crate::{InputEvent, InputState};

impl<T: SelectableItem> EventEmitter<SelectEvent<T::Value>> for SelectState<T> {}

impl<V> SelectEvent<V> {
    fn values(&self) -> &[V] {
        match self {
            Self::Confirm(value) => std::slice::from_ref(value),
            Self::Change(values) => values,
        }
    }
}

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
            revision: 0,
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

    /// Refresh options without emitting a user change. Preserve the query, highlight by value
    /// and scroll offset. If the highlighted item disappears, stay near its old row.
    pub fn set_items(&mut self, mut items: Vec<T>, _: &mut Window, cx: &mut Context<Self>) {
        let highlighted = self.highlighted_index.map(|ix| self.items[ix].value().clone());
        let old_row = self.highlighted_row();
        let values = self.selected_values();
        self.retained = match self.missing_selection {
            MissingSelection::Clear => Vec::new(),
            MissingSelection::Retain | MissingSelection::KeepInMenu => self
                .selected_items()
                .filter(|old| !items.iter().any(|item| item.value() == old.value()))
                .cloned()
                .collect(),
        };
        if self.missing_selection == MissingSelection::KeepInMenu {
            items.append(&mut self.retained);
        }
        self.typeahead.clear();
        self.items = items;
        self.search_labels = None;
        self.select_values(&values);
        self.rebuild_filter(cx);
        let matched_row = highlighted.and_then(|value| {
            self.filtered_indices
                .iter()
                .position(|&i| *self.items[i].value() == value)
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
        cx.notify();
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

    pub(super) fn selected_items(&self) -> impl Iterator<Item = &T> {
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

    pub(super) fn ensure_search(&mut self, placeholder: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let sub = cx.subscribe(&input, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.filter(cx);
            }
        });
        self.search_input = Some((input, sub));
    }

    fn rebuild_filter(&mut self, cx: &App) {
        let query = self
            .search_input
            .as_ref()
            .map(|(s, _)| s.read(cx).value().trim().to_lowercase())
            .unwrap_or_default();
        self.revision = self.revision.wrapping_add(1);
        self.filtered_indices.clear();
        if query.is_empty() {
            self.filtered_indices.extend(0..self.items.len());
        } else {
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
        self.rebuild_filter(cx);
        if !self.filtered_indices.is_empty() {
            self.list.scroll_to_top();
        }
        self.highlighted_index = self.filtered_indices.first().copied();
        cx.notify();
    }

    pub(super) fn open_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            return;
        }
        self.open = true;
        if let Some((s, _)) = &self.search_input
            && !s.read(cx).value().is_empty()
        {
            s.update(cx, |s, cx| s.set_value("", window, cx));
            self.filter(cx);
        } else {
            self.revision = self.revision.wrapping_add(1);
            cx.notify();
        }
        self.highlighted_index = self
            .selected_indices
            .first()
            .copied()
            .or(self.filtered_indices.first().copied());
        if let Some(i) = self.highlighted_index {
            // Reopening clears search, so the full list is in item order.
            self.list.reveal(i);
        }
        match &self.search_input {
            Some((s, _)) => s.update(cx, |s, cx| s.focus(window, cx)),
            None => self.menu_focus.focus(window, cx),
        }
    }

    pub(super) fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.typeahead.clear();
        self.open = false;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn pick(&mut self, ix: usize, revision: u64, window: &mut Window, cx: &mut Context<Self>) {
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
        self.selected_indices = vec![ix];
        self.close_menu(window, cx);
        cx.emit(SelectEvent::Confirm(self.items[ix].value().clone()));
    }

    fn highlighted_row(&self) -> Option<usize> {
        self.highlighted_index
            .and_then(|index| self.filtered_indices.binary_search(&index).ok())
    }

    /// Keyboard navigation moves through filtered rows. The highlight tracks the original item.
    pub(super) fn move_highlight(&mut self, step: Step, cx: &mut Context<Self>) {
        self.typeahead.clear();
        let current = self.highlighted_row();
        let Some(row) = step.bounded(self.filtered_indices.len(), current) else {
            return;
        };
        self.highlight(row, cx);
    }

    pub(super) fn type_to_select(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn command(&mut self, action: PopupAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            PopupAction::Open => self.open_menu(window, cx),
            PopupAction::Dismiss => self.close_menu(window, cx),
            PopupAction::Confirm => self.confirm_highlighted(window, cx),
            PopupAction::Move(step) => self.move_highlight(step, cx),
            PopupAction::Traverse { backwards } => {
                self.close_menu(window, cx);
                crate::surface::traverse(backwards, window, cx);
            }
        }
    }

    pub(super) fn confirm_highlighted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.highlighted_index {
            self.pick(index, self.revision, window, cx);
        }
    }
}

impl SelectState<SelectItem> {
    /// Start a single selection by value. Use `None` for an empty field.
    /// Missing values leave the field empty. Search is off by default.
    ///
    /// ```no_run
    /// use gpui::{App, AppContext, Context, Entity, IntoElement, px};
    /// # use treen_ui as treen;
    /// use treen::{Select, SelectItem, SelectState};
    ///
    /// struct Page { select: Entity<SelectState> }
    ///
    /// impl Page {
    ///     fn new(cx: &mut Context<Self>) -> Self {
    ///         let options = vec![SelectItem::new("a", "Alpha"), SelectItem::new("b", "Beta")];
    ///         let select = cx.new(|cx| SelectState::with_value(options, Some("a"), cx));
    ///         Self { select }
    ///     }
    ///
    ///     fn field(&self) -> impl IntoElement {
    ///         Select::new(&self.select)
    ///             .accessibility_label("Team")
    ///             .menu_max_height(px(280.))
    ///     }
    ///
    ///     fn value<'a>(&self, cx: &'a App) -> Option<&'a str> {
    ///         self.select.read(cx).selected_value().map(|value| value.as_ref())
    ///     }
    /// }
    /// ```
    pub fn with_value(options: Vec<SelectItem>, value: Option<&str>, cx: &App) -> Self {
        let selected = value.and_then(|value| options.iter().position(|item| item.value.as_ref() == value));
        Self::new(options, selected, cx)
    }

    /// Start a multiple selection by value. Use `&[]` to start with no selections.
    /// This enables [`Self::multiple`] even when the initial list is empty.
    ///
    /// ```no_run
    /// use gpui::{Context, Entity, SharedString};
    /// # use treen_ui as treen;
    /// use treen::{SelectItem, SelectState};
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

impl<T: SelectableItem> SelectState<T> {
    /// Create the GPUI entity and handle a single selection after the menu closes.
    /// Configure search before calling this method. For multiple selection use [`Self::on_change`].
    ///
    /// ```no_run
    /// use gpui::{Context, Entity, SharedString, Window};
    /// # use treen_ui as treen;
    /// use treen::{SelectItem, SelectState};
    ///
    /// struct Page { selected: Option<SharedString> }
    ///
    /// fn select(window: &mut Window, cx: &mut Context<Page>) -> Entity<SelectState> {
    ///     let options = vec![SelectItem::new("active", "Active")];
    ///     SelectState::with_value(options, None, cx)
    ///         .searchable(true)
    ///         .on_confirm(window, cx, |page, value, _, cx| {
    ///             page.selected = Some(value.clone());
    ///             cx.notify();
    ///         })
    /// }
    /// ```
    pub fn on_confirm<V: 'static>(
        self,
        window: &mut Window,
        cx: &mut Context<V>,
        on_confirm: impl Fn(&mut V, &T::Value, &mut Window, &mut Context<V>) + 'static,
    ) -> Entity<Self> {
        let state = cx.new(|_| self);
        cx.subscribe_in(
            &state,
            window,
            move |this, _, event: &SelectEvent<T::Value>, window, cx| {
                if let SelectEvent::Confirm(value) = event {
                    on_confirm(this, value, window, cx);
                }
            },
        )
        .detach();
        state
    }

    /// Create the GPUI entity and borrow the selected values on each user change.
    /// Multiple selection reports the full list in menu order after each toggle.
    /// Single selection reports a one-element slice on confirmation.
    pub fn on_change<V: 'static>(
        self,
        cx: &mut Context<V>,
        on_change: impl Fn(&mut V, &[T::Value], &mut Context<V>) + 'static,
    ) -> Entity<Self> {
        let state = cx.new(|_| self);
        cx.subscribe(&state, move |this, _, event: &SelectEvent<T::Value>, cx| {
            on_change(this, event.values(), cx);
        })
        .detach();
        state
    }

    /// Like [Self::on_change], with access to the window that owns the subscription.
    /// Single selections notify on confirmation, including reselection. Multiple
    /// selections notify on each toggle. Programmatic updates remain silent.
    pub fn on_change_in<V: 'static>(
        self,
        window: &mut Window,
        cx: &mut Context<V>,
        on_change: impl Fn(&mut V, &[T::Value], &mut Window, &mut Context<V>) + 'static,
    ) -> Entity<Self> {
        let state = cx.new(|_| self);
        cx.subscribe_in(
            &state,
            window,
            move |this, _, event: &SelectEvent<T::Value>, window, cx| on_change(this, event.values(), window, cx),
        )
        .detach();
        state
    }
}
