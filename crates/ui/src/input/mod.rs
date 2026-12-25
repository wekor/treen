//! The page owns the editor state. Treen Base handles native text input, history and selection.
//! This layer supplies the field frame, labels, adornments and menu.

mod view;

use gpui::*;
pub use treen_base::input::{InputEvent, InputState};

use crate::{ActiveTheme as _, Icon, IconName, Sizable, Size};

/// A single-line text input.
#[derive(IntoElement)]
#[must_use]
pub struct Input {
    state: Entity<InputState>,
    size: Size,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    disabled: bool,
    read_only: bool,
    label: Option<SharedString>,
    cleanable: bool,
    mask_toggle: bool,
    strong_border: bool,
    invalid: bool,
    style: StyleRefinement,
}

impl Input {
    /// Bind a single-line input to an existing editing state.
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            size: Size::Medium,
            prefix: None,
            suffix: None,
            disabled: false,
            read_only: false,
            label: None,
            cleanable: false,
            mask_toggle: false,
            strong_border: false,
            invalid: false,
            style: StyleRefinement::default(),
        }
    }

    /// Before the text: a search icon, a unit.
    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    /// After the text.
    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    /// Set the name announced for the input.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Keep focus, text selection and copy available while blocking user edits.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Disable editing and interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A × at its end, while it holds text, that empties it.
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.cleanable = cleanable;
        self
    }

    /// An eye at its end that shows or hides a password.
    pub fn mask_toggle(mut self) -> Self {
        self.mask_toggle = true;
        self
    }

    /// Increase contrast at rest, keeping the focus and error borders.
    pub fn strong_border(mut self) -> Self {
        self.strong_border = true;
        self
    }

    /// Show the error border when validation fails.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
}

impl Sizable for Input {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for Input {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A search box on the page background.
pub fn search_input(state: &Entity<InputState>, cx: &App) -> Input {
    Input::new(state)
        .bg(cx.theme().background)
        .prefix(Icon::new(IconName::Search))
}

/// A search box inside a menu or palette whose container already draws the frame.
pub fn inline_search(state: &Entity<InputState>) -> Input {
    Input::new(state)
        .border_0()
        .shadow_none()
        .bg(transparent_black())
        .prefix(Icon::new(IconName::Search))
}

#[cfg(test)]
mod tests;
