//! One dropdown for single and multiple selection, with optional search in either mode.
//! Treen Base owns the combo box, popup navigation and optional search editor.

mod item;
mod state;
mod view;

pub use item::{SelectItem, SelectableItem};

use crate::style::COMPACT_MENU_HEIGHT;
use crate::{InputState, Sizable, Size};
use gpui::*;
use treen_base::VirtualList;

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

/// Persistent items, selection and menu state for one [`Select`].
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
    typeahead: treen_base::Typeahead,
    search_input: Option<(Entity<InputState>, Subscription)>,
    // Built on the first nonempty search, discarded when the owner replaces the rows.
    search_labels: Option<Vec<String>>,
    /// Maps each filtered row back to its original item index, in ascending order.
    filtered_indices: Vec<usize>,
    focus: FocusHandle,
    menu_focus: FocusHandle,
    list: VirtualList,
    /// Reject events from options drawn before a filter or data change.
    revision: u64,
}

/// A dropdown backed by a persistent [`SelectState`].
///
/// Configure selection and search on the state when creating the field. Configure
/// appearance on `Select` when rendering it. The trigger uses the theme background.
#[derive(IntoElement)]
#[must_use]
pub struct Select<T: SelectableItem> {
    state: Entity<SelectState<T>>,
    size: Size,
    placeholder: Option<SharedString>,
    search_placeholder: Option<SharedString>,
    menu_max_height: Pixels,
    menu_width: Option<Pixels>,
    disabled: bool,
    label: Option<SharedString>,
    invalid: bool,
    style: StyleRefinement,
}

impl<T: SelectableItem> Select<T> {
    /// Render an existing field. Reuse the same state across renders to keep focus and selection.
    pub fn new(state: &Entity<SelectState<T>>) -> Self {
        Self {
            state: state.clone(),
            size: Size::Medium,
            placeholder: None,
            search_placeholder: None,
            menu_max_height: px(320.),
            menu_width: None,
            disabled: false,
            label: None,
            invalid: false,
            style: StyleRefinement::default(),
        }
    }

    /// Use the theme's error border when validation fails.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Text shown in the closed field when the selection is empty.
    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// Hint for the menu's search input. Enable it with [`SelectState::searchable`] on the state.
    pub fn search_placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.search_placeholder = Some(text.into());
        self
    }

    /// Keep room for the fields below a picker in a short dialog.
    pub fn compact_menu(self) -> Self {
        self.menu_max_height(COMPACT_MENU_HEIGHT)
    }

    /// Show more rows when the dropdown has room to expand.
    pub fn large_menu(self) -> Self {
        self.menu_max_height(px(420.))
    }

    /// Limit the scrollable rows to this height (320 px by default).
    /// The search field and menu padding are outside this limit.
    pub fn menu_max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.menu_max_height = height.into();
        self
    }

    /// Override the trigger width for the menu. The minimum menu width is 144 px.
    pub fn menu_width(mut self, width: impl Into<Pixels>) -> Self {
        self.menu_width = Some(width.into());
        self
    }

    /// Prevent user input and close the menu if it is open.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Provide a screen reader name when the surrounding form has no field label.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl<T: SelectableItem> Sizable for Select<T> {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl<T: SelectableItem> Styled for Select<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[cfg(test)]
mod tests;
