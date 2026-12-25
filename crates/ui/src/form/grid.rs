//! Arrange the fields in a form and give each an index within its grid.

use crate::ActiveTheme as _;
use gpui::prelude::FluentBuilder as _;
use gpui::*;

use crate::Field;

/// A form's fields, in `columns` columns.
#[derive(IntoElement)]
#[must_use]
pub struct Form {
    columns: u16,
    fields: Vec<Field>,
    style: StyleRefinement,
}

/// A form, its fields one under another.
pub fn v_form() -> Form {
    Form {
        columns: 1,
        fields: Vec::new(),
        style: StyleRefinement::default(),
    }
}

impl Form {
    /// Arrange fields in this many columns. Zero selects the single-column layout.
    pub fn columns(mut self, columns: u16) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// Append a field in layout order.
    pub fn child(mut self, field: Field) -> Self {
        self.fields.push(field);
        self
    }

    /// Append fields in layout order.
    pub fn children(mut self, fields: impl IntoIterator<Item = Field>) -> Self {
        self.fields.extend(fields);
        self
    }
}

impl Styled for Form {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Form {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let columns = self.style.grid_cols.map_or(self.columns, |grid| grid.repeat);
        div()
            .w_full()
            .grid()
            .grid_cols(columns)
            .gap_x(cx.theme().space().s16)
            .gap_y(cx.theme().space().s16)
            .map(crate::overrides(&self.style))
            .children(
                self.fields
                    .into_iter()
                    .enumerate()
                    .map(|(i, field)| field.in_grid(i, columns)),
            )
    }
}
