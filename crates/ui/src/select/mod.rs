//! One dropdown for single and multiple selection, with optional search in either mode.
//! Treen Base owns the combo box, popup navigation and optional search editor.

mod view;

use crate::style::COMPACT_MENU_HEIGHT;
use crate::{Sizable, Size};
use gpui::*;
pub use treen_base::select::{MissingSelection, SelectEvent, SelectItem, SelectState, SelectableItem};

/// A dropdown backed by a persistent [`SelectState`].
///
/// Configure selection and search on the state when creating the field. Configure
/// appearance on `Select` when rendering it. The trigger uses the theme background.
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
