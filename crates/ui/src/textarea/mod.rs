use gpui::prelude::FluentBuilder as _;
use gpui::*;

use crate::text_editor::{editor, frame};
use crate::{ActiveTheme as _, Size};
pub use treen_base::input::TextareaState;

const MIN_HEIGHT: Pixels = px(64.);

/// A wrapping, scrollable field sized in rows.
#[derive(IntoElement)]
#[must_use]
pub struct Textarea {
    state: Entity<TextareaState>,
    disabled: bool,
    read_only: bool,
    label: Option<SharedString>,
    strong_border: bool,
    invalid: bool,
    style: StyleRefinement,
}

impl Textarea {
    /// Bind a multiline editor to an existing editing state.
    pub fn new(state: &Entity<TextareaState>) -> Self {
        Self {
            state: state.clone(),
            disabled: false,
            read_only: false,
            label: None,
            strong_border: false,
            invalid: false,
            style: StyleRefinement::default(),
        }
    }

    /// Set the name announced for the editor.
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

    /// Increase contrast at rest, keeping the focus and error borders.
    pub fn strong_border(mut self) -> Self {
        self.strong_border = true;
        self
    }

    /// Apply the validation error appearance.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
}

impl Styled for Textarea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Textarea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state.clone();
        let options = crate::field::control_state(self.invalid, self.disabled, self.read_only);
        let field = editor(&state, options, Role::MultilineTextInput, self.label, window, cx);
        let theme = cx.theme();
        let focused = !self.disabled && state.read(cx).focus_handle(cx).is_focused(window);
        frame(&state, ("textarea", state.entity_id()), Size::Medium, options, cx)
            .py(theme.space().s8)
            .px(Size::Medium.control_padding(theme))
            .min_h(MIN_HEIGHT)
            .when(self.strong_border && !focused && !options.invalid, |d| {
                d.border_color(theme.strong_border())
            })
            .map(crate::overrides(&self.style))
            .map(|d| crate::field::field_outline(d, focused, options, cx))
            .child(field)
    }
}
