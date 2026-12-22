use gpui::{AnyElement, App, SharedString};

/// How [`Select`](super::Select) reads and displays a custom item.
///
/// Use [`SelectItem::new`] for a text value and label. Implement this trait when the
/// value has a different type or the menu and the closed field need different layouts.
/// Search is optional and enabled separately with [`SelectState::searchable`](super::SelectState::searchable).
///
/// ```
/// use gpui::SharedString;
/// # use treen_ui as treen;
/// use treen::SelectableItem;
///
/// #[derive(Clone)]
/// struct Project {
///     id: u32,
///     name: SharedString,
/// }
///
/// impl SelectableItem for Project {
///     type Value = u32;
///
///     fn label(&self) -> SharedString { self.name.clone() }
///     fn value(&self) -> &u32 { &self.id }
/// }
///
/// let project = Project { id: 7, name: "Atlas".into() };
/// assert_eq!(project.label().as_ref(), "Atlas");
/// assert_eq!(*project.value(), 7);
/// ```
pub trait SelectableItem: Clone + 'static {
    /// The type passed to selection callbacks.
    type Value: Clone + PartialEq + 'static;

    /// Text used for search and screen readers, including for custom rows.
    fn label(&self) -> SharedString;

    /// Stable identity used to preserve the selection when the list changes.
    fn value(&self) -> &Self::Value;

    /// Override the menu row. Returning `None` displays the label.
    fn render_item(&self, _: &App) -> Option<AnyElement> {
        None
    }

    /// Override the selected content in the closed field. In multiple mode,
    /// the field falls back to labels if any selected item returns `None`.
    fn render_value(&self, _: &App) -> Option<AnyElement> {
        None
    }
}

impl SelectableItem for SharedString {
    type Value = SharedString;
    fn label(&self) -> SharedString {
        self.clone()
    }
    fn value(&self) -> &SharedString {
        self
    }
}

impl SelectableItem for &'static str {
    type Value = &'static str;
    fn label(&self) -> SharedString {
        SharedString::new_static(self)
    }
    fn value(&self) -> &&'static str {
        self
    }
}

/// A text option for [`Select`](super::Select). Use a unique value even when two labels match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectItem {
    /// The value returned to the page.
    pub value: SharedString,
    /// Display text, also used for search and accessibility.
    pub label: SharedString,
}

impl SelectItem {
    /// The value comes first, as in `SelectItem::new("active", "Active")`.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

impl SelectableItem for SelectItem {
    type Value = SharedString;

    fn label(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &SharedString {
        &self.value
    }
}
