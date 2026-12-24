//! A labeled control, its help text and validation feedback.

pub(crate) mod choice;
mod frame;

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use crate::ActiveTheme as _;
pub use frame::picker_trigger;
pub(crate) use frame::{apply_state, field_frame, picker_with_state};
use treen_base::field::FieldInfo;
pub(crate) use treen_base::field::{control_name, control_state, describe, feedback, outside_field, register_focus};
use treen_theme::StatusColor;

type Draw = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Words, or something drawn in their place.
enum Words {
    Text(SharedString),
    Drawn(Draw),
}

impl Words {
    fn text(&self) -> Option<SharedString> {
        match self {
            Self::Text(text) => Some(text.clone()),
            Self::Drawn(_) => None,
        }
    }

    fn element(self, window: &mut Window, cx: &mut App) -> AnyElement {
        match self {
            Words::Text(t) => t.into_any_element(),
            Words::Drawn(f) => f(window, cx),
        }
    }
}

/// Create a labeled form field.
pub fn field() -> Field {
    Field::new()
}

/// A control with a label, help text and validation feedback.
#[derive(IntoElement)]
#[must_use]
pub struct Field {
    index: usize,
    label: Option<Words>,
    name: Option<SharedString>,
    labelled: bool,
    description: Option<Words>,
    error: Option<SharedString>,
    required: bool,
    col_span: u16,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Default for Field {
    fn default() -> Self {
        Self::new()
    }
}

impl Field {
    /// Create an empty field that can wrap a form control.
    pub fn new() -> Self {
        Self {
            index: 0,
            label: None,
            name: None,
            labelled: true,
            description: None,
            error: None,
            required: false,
            col_span: 1,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Distinguish repeated labels and prevent implicit columns in narrow forms.
    pub(crate) fn in_grid(mut self, index: usize, columns: u16) -> Self {
        self.index = index;
        self.col_span = self.col_span.min(columns).max(1);
        self
    }

    /// Show a label above the control. Pressing plain text focuses the first
    /// enabled control that registers a target in this field.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(Words::Text(label.into()));
        self
    }

    /// Supply the same text to the control when the label is custom content.
    pub fn accessibility_label(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Build custom label content when the field renders.
    pub fn label_fn<E: IntoElement>(mut self, label: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        self.label = Some(Words::Drawn(Rc::new(move |w, cx| label(w, cx).into_any_element())));
        self
    }

    /// Reserve the label line to align this control with adjacent fields.
    pub fn label_indent(mut self, labelled: bool) -> Self {
        self.labelled = labelled;
        self
    }

    /// Supply supporting text for the control.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(Words::Text(description.into()));
        self
    }

    /// Build custom supporting content below the control.
    pub fn description_fn<E: IntoElement>(
        mut self,
        description: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.description = Some(Words::Drawn(Rc::new(move |w, cx| {
            description(w, cx).into_any_element()
        })));
        self
    }

    /// Show validation feedback on the label, the nested controls and their accessible nodes.
    pub fn error(mut self, error: Option<SharedString>) -> Self {
        self.error = error;
        self
    }

    /// Mark the field as required and append an asterisk to its label.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Span at least one column and at most the width of the enclosing form.
    pub fn col_span(mut self, columns: u16) -> Self {
        self.col_span = columns;
        self
    }
}

impl ParentElement for Field {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Field {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Field {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let space = t.space();
        let (destructive, muted) = (t.status(StatusColor::Destructive).text, t.muted_foreground);
        let small = t.typography().small;
        let wrong = self.error.is_some();
        let name = self.name.or_else(|| self.label.as_ref().and_then(Words::text));
        let help = self.description.as_ref().and_then(Words::text);
        let description_text = match (help, self.error.clone()) {
            (Some(hint), Some(error)) => Some(format!("{hint}\n{error}").into()),
            (hint, error) => hint.or(error),
        };
        let status = treen_base::ControlState {
            required: self.required,
            invalid: wrong,
            ..Default::default()
        };
        let mut info = FieldInfo::new(name, description_text, status);
        let label = match (self.labelled, self.label) {
            (true, Some(words)) => Some(
                div()
                    .when(matches!(words, Words::Text(_)), |d| info.bind_label(d))
                    .when(wrong, |d| d.text_color(destructive))
                    .flex()
                    .items_center()
                    .gap(space.xs)
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(relative(t.typography().leading_snug))
                    .child(div().min_w_0().overflow_x_hidden().child(words.element(window, cx)))
                    .when(self.required, |d| d.child(div().text_color(destructive).child("*"))),
            ),
            _ => None,
        };
        let description = self.description.map(|words| {
            div()
                .min_w_0()
                .text_size(small.text_size())
                .line_height(relative(small.line_height))
                .text_color(muted)
                .child(words.element(window, cx))
        });
        let error = self.error.map(|e| {
            div()
                .min_w_0()
                .text_size(small.text_size())
                .line_height(relative(small.line_height))
                .text_color(destructive)
                .child(e)
        });
        let under = (description.is_some() || error.is_some()).then(|| {
            div()
                .mt(space.xs)
                .flex()
                .flex_col()
                .gap(space.xxs)
                .children(description)
                .children(error)
        });
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .col_span(self.col_span)
            .map(crate::overrides(&self.style))
            .children(label.map(|l| l.mb(space.sm)))
            .child(info.group(self.index, div().w_full().min_w_0().children(self.children)))
            .children(under)
    }
}

#[cfg(test)]
mod tests;
