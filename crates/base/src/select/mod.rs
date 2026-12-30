//! Persistent selection, search and focus for single and multiple choice lists.
//! The view supplies the trigger, option content, placement and localized text.

mod interaction;
mod item;
mod model;
mod options;
#[cfg(test)]
mod tests;

use crate::input::{InputEvent, InputState};
use crate::{ListRevision, Typeahead, VirtualList};
use gpui::*;
pub use interaction::{listbox, trigger};
pub use item::{SelectItem, SelectableItem};
pub use options::{OptionRow, options};

/// A user action in the menu. Updating the selection from code does not emit an event.
pub enum SelectEvent<V> {
    /// A single selection has been confirmed and the menu has closed.
    Confirm(V),
    /// The selected values in menu order after a multiple selection changes.
    Change(Vec<V>),
}

/// What to do when [SelectState::set_items] no longer contains a selected value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MissingSelection {
    /// Remove missing values silently. This is the default.
    #[default]
    Clear,
    /// Keep the last known label, custom content and value until replaced or cleared.
    /// Missing options are not selectable in the menu.
    Retain,
    /// Append the missing selections to the refreshed menu so users can deselect them.
    /// A deselected item disappears on the next refresh unless the source returns it.
    KeepInMenu,
}

/// Persistent items, selection and menu state for one select field.
///
/// Create once per field. Use [`Self::with_value`] for single selection or
/// [`Self::with_values`] for multiple selection. Both accept [`SelectItem`]s.
/// For custom items, use [`Self::with_selected_value`] or [`Self::with_selected_values`].
/// Add [`Self::searchable`] in either mode to filter menu rows by label.
pub struct SelectState<T: SelectableItem = SelectItem> {
    items: Vec<T>,
    missing_selection: MissingSelection,
    retained: Vec<T>,
    /// Sorted, unique indices into `items`. Filtering must preserve hidden selections.
    selected_indices: Vec<usize>,
    multiple: bool,
    searchable: bool,
    open: bool,
    /// Original item index targeted by the pointer or keyboard before confirmation.
    highlighted_index: Option<usize>,
    typeahead: Typeahead,
    search_input: Option<(Entity<InputState>, Subscription)>,
    // Built on the first nonempty search, discarded when the owner replaces the rows.
    search_labels: Option<Vec<String>>,
    /// Maps each filtered row back to its original item index, in ascending order.
    filtered_indices: Vec<usize>,
    focus: FocusHandle,
    menu_focus: FocusHandle,
    list: VirtualList,
    /// Reject events from options drawn before a filter or data change.
    revision: ListRevision,
}

impl<T: SelectableItem> Focusable for SelectState<T> {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl<T: SelectableItem> SelectState<T> {
    /// Synchronize the open editor's hint with the view. Disabling an open field
    /// cancels the popup without focusing the now disabled trigger.
    pub fn prepare(
        state: &Entity<Self>,
        disabled: bool,
        placeholder: impl FnOnce() -> SharedString,
        window: &mut Window,
        cx: &mut App,
    ) {
        let current = state.read(cx);
        if !current.open {
            return;
        }
        if disabled {
            state.update(cx, |s, cx| s.dismiss(false, window, cx));
        } else if let Some(input) = current.search_input().cloned() {
            input.update(cx, |input, cx| input.set_placeholder(placeholder(), window, cx));
        }
    }

    /// Whether the options are visible.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The search editor, created when a searchable menu first opens and reused on reopen.
    pub fn search_input(&self) -> Option<&Entity<InputState>> {
        self.search_input.as_ref().map(|(input, _)| input)
    }

    /// Original item indices in the order shown by the current filter.
    pub fn filtered_indices(&self) -> &[usize] {
        &self.filtered_indices
    }

    /// Original index of the option under the pointer or keyboard cursor.
    pub fn highlighted_index(&self) -> Option<usize> {
        self.highlighted_index
    }

    /// Scroll position of the virtualized options.
    pub fn scroll(&self) -> crate::ScrollTarget {
        self.list.scroll()
    }

    fn owns_focus(&self, window: &Window, cx: &App) -> bool {
        self.menu_focus.contains_focused(window, cx)
            || self
                .search_input()
                .is_some_and(|input| input.focus_handle(cx).is_focused(window))
    }

    fn create_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).in_combo_box());
        let sub = cx.subscribe(&input, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.filter(cx);
            }
        });
        self.search_input = Some((input, sub));
    }

    /// Open the list, reset the query and focus the editor or list box.
    pub fn open_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            return;
        }
        if self.searchable && self.search_input.is_none() {
            self.create_search(window, cx);
        }
        self.open = true;
        if let Some((s, _)) = &self.search_input
            && !s.read(cx).value().is_empty()
        {
            s.update(cx, |s, cx| s.set_value("", window, cx));
            self.filter(cx);
        } else {
            self.revision.advance();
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

    /// Close and return to the trigger only when the popup still owns focus.
    pub fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(true, window, cx);
    }

    fn dismiss(&mut self, restore: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.typeahead.clear();
        self.open = false;
        if self.owns_focus(window, cx) {
            if restore {
                self.focus.focus(window, cx);
            } else {
                window.blur(cx);
            }
        }
        cx.notify();
    }
}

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
    /// Create the GPUI entity and handle a single selection after the menu closes.
    /// Configure search before calling this method. For multiple selection use [`Self::on_change`].
    ///
    /// ```no_run
    /// use gpui::{Context, Entity, SharedString, Window};
    /// use treen_base::select::{SelectItem, SelectState};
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
