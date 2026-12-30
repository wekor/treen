use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::{Pressable, input::Spin};

use crate::InputState;
use crate::style::BORDER_WIDTH;
use crate::text_editor::{editor, frame};
use crate::{ActiveTheme as _, Icon, IconName, Sizable, Size, tr};

/// A centered spin button with optional unit and an adjustable range.
#[derive(IntoElement)]
#[must_use]
pub struct NumberInput {
    state: Entity<InputState>,
    size: Size,
    suffix: Option<AnyElement>,
    disabled: bool,
    read_only: bool,
    label: Option<SharedString>,
    invalid: bool,
    style: StyleRefinement,
}

impl NumberInput {
    /// Bind the numeric editor and its step controls to an input state.
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            size: Size::Medium,
            suffix: None,
            disabled: false,
            read_only: false,
            label: None,
            invalid: false,
            style: StyleRefinement::default(),
        }
    }

    /// Show the invalid state on the field and its accessibility node.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Set the accessible name of the numeric editor.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Unit text follows the field's muted suffix color.
    pub fn unit(self, unit: impl Into<SharedString>) -> Self {
        self.suffix(div().text_xs().child(unit.into()))
    }

    /// Custom content after the value.
    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    /// Keep focus, text selection and copy available while blocking user edits.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Disable the editor and its step controls.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Sizable for NumberInput {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for NumberInput {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for NumberInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        let disabled = self.disabled;
        let options = crate::field::control_state(self.invalid, self.disabled, self.read_only);
        let field = editor(&state, options, Role::SpinButton, self.label, window, cx);
        let theme = cx.theme();
        let focused = !disabled && state.read(cx).focus_handle(cx).is_focused(window);
        let height = self.size.control_height(theme);
        let muted = theme.muted_foreground;
        let (tint, pressed) = (theme.input.opacity(0.4), theme.input.opacity(0.6));
        let inner = (self.size.control_radius(theme) - px(1.)).max(px(0.));
        let step = |direction| {
            let (id, icon, name) = match direction {
                Spin::Decrease => ("decrease", IconName::Minus, tr("common.decrease")),
                Spin::Increase => ("increase", IconName::Plus, tr("common.increase")),
            };
            let enabled = state.read(cx).can_spin(direction);
            let state = state.clone();
            Pressable::new(id)
                .accessibility_label(name)
                .tab_stop(false)
                .disabled(!enabled)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .w(height - BORDER_WIDTH * 2.)
                .h_full()
                .text_color(muted)
                .when(!enabled, |b| b.opacity(theme.tokens().disabled_opacity))
                .when(enabled, |b| b.hover(move |s| s.bg(tint)).active(move |s| s.bg(pressed)))
                .child(Icon::new(icon).small())
                .on_click(move |_, window, cx| {
                    state.update(cx, |s, cx| {
                        s.focus(window, cx);
                        s.spin(direction, window, cx);
                    });
                })
        };
        let field = field.flex_1().min_w_0();
        let inset = theme.space().s4;
        let content = if let Some(suffix) = self.suffix {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .h_full()
                .items_center()
                .gap(inset)
                .px(inset)
                .child(field)
                .child(div().flex_none().text_color(muted).child(suffix))
                .into_any_element()
        } else {
            field.mx(inset).into_any_element()
        };
        frame(&state, ("number-input", state.entity_id()), self.size, options, cx)
            .h(height)
            .font_features(crate::style::tabular_numbers(window.text_style().font_features))
            .map(crate::overrides(&self.style))
            .map(|d| crate::field::field_outline(d, focused, options, cx))
            .flex()
            .items_center()
            .child(step(Spin::Decrease).rounded_l(inner))
            .child(content)
            .child(step(Spin::Increase).rounded_r(inner))
    }
}
