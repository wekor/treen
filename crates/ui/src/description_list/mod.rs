//! Label and value pairs laid out in rows. Items may span several columns.

use gpui::prelude::FluentBuilder as _;
use gpui::*;

use crate::ActiveTheme as _;

/// Align labels across rows, leaving space for the value in narrow cells.
const LABEL_WIDTH: Pixels = px(96.);

/// One label and an optional value.
pub struct DescriptionItem {
    label: SharedString,
    value: Option<AnyElement>,
    span: usize,
}

impl DescriptionItem {
    /// Create a labeled entry without a value.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: None,
            span: 1,
        }
    }

    /// Set the content displayed for this label.
    pub fn value(mut self, value: impl IntoElement) -> Self {
        self.value = Some(value.into_any_element());
        self
    }
}

/// A grid of label and value pairs.
#[derive(IntoElement)]
#[must_use]
pub struct DescriptionList {
    id: ElementId,
    items: Vec<DescriptionItem>,
    columns: usize,
    bordered: bool,
}

impl DescriptionList {
    /// Arrange labels and values side by side.
    #[track_caller]
    pub fn horizontal() -> Self {
        Self {
            id: std::panic::Location::caller().into(),
            items: Vec::new(),
            columns: 3,
            bordered: true,
        }
    }

    /// Distinguish sibling lists created at the same call site.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Set the number of entries per row.
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// Choose whether to draw borders around entries.
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Add a pair spanning at least one column and at most the final column count.
    pub fn item(mut self, label: impl Into<SharedString>, value: impl IntoElement, span: usize) -> Self {
        self.items.push(DescriptionItem {
            label: label.into(),
            value: Some(value.into_any_element()),
            span: span.max(1),
        });
        self
    }

    /// Append entries in display order.
    pub fn children(mut self, items: impl IntoIterator<Item = DescriptionItem>) -> Self {
        self.items.extend(items);
        self
    }
}

impl RenderOnce for DescriptionList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let (rule, muted) = (t.border, t.muted_foreground);
        let rows = rows(self.items, self.columns);
        let n = rows.len();
        let columns = self.columns as f32;
        div()
            .id(self.id)
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(self.bordered, |d| {
                d.rounded(t.radius().r10).border_1().border_color(rule)
            })
            .children(rows.into_iter().enumerate().map(|(i, row)| {
                div()
                    .flex()
                    .when(self.bordered && i + 1 < n, |d| d.border_b_1().border_color(rule))
                    .children(row.into_iter().enumerate().map(|(column, item)| {
                        div()
                            .flex()
                            .flex_1()
                            .flex_basis(relative(item.span as f32 / columns))
                            .min_w_0()
                            .px(t.space().s12)
                            .py(t.space().s8)
                            .gap(t.space().s12)
                            .child(
                                div()
                                    .w(LABEL_WIDTH)
                                    .max_w(relative(0.5))
                                    .min_w_0()
                                    .flex_none()
                                    .text_color(muted)
                                    .child(Text::new(("term", i * self.columns + column).into(), item.label)),
                            )
                            .child(div().flex_1().min_w_0().children(item.value))
                    }))
            }))
    }
}

fn rows(items: Vec<DescriptionItem>, columns: usize) -> Vec<Vec<DescriptionItem>> {
    let mut rows = Vec::new();
    let mut remaining = 0;
    for mut item in items {
        item.span = item.span.min(columns);
        if item.span > remaining {
            rows.push(Vec::new());
            remaining = columns;
        }
        remaining -= item.span;
        if let Some(row) = rows.last_mut() {
            row.push(item);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::{DescriptionItem, DescriptionList, rows};
    use crate::tests::themed_app;
    use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window, div, px};

    #[test]
    fn full_width_and_partial_rows_use_the_final_column_count() {
        assert!(rows(Vec::new(), 3).is_empty());
        let list = DescriptionList::horizontal()
            .item("a", div(), 0)
            .item("b", div(), 1)
            .item("c", div(), usize::MAX)
            .item("d", div(), 1)
            .columns(2);
        let rows = rows(list.items, list.columns);
        assert_eq!(rows.iter().map(Vec::len).collect::<Vec<_>>(), [2, 1, 1]);
        assert_eq!(rows[1][0].span, 2);
    }

    #[test]
    fn narrow_columns_leave_room_for_values_and_wide_labels_align() {
        struct Details;
        impl Render for Details {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let value = |name: &'static str| div().debug_selector(|| name.into()).w_full().child("12");
                div()
                    .child(
                        div()
                            .w(px(128.))
                            .child(DescriptionList::horizontal().columns(0).bordered(false).item(
                                "项目名称 Project name",
                                value("narrow"),
                                1,
                            )),
                    )
                    .child(
                        div().w(px(420.)).child(
                            DescriptionList::horizontal()
                                .columns(1)
                                .children([
                                    DescriptionItem::new("Empty"),
                                    DescriptionItem::new("A").value(value("short")),
                                ])
                                .item("Long label with multiple words", value("long"), 1),
                        ),
                    )
            }
        }
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Details);
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let narrow = cx.debug_bounds("narrow").unwrap();
        assert!(narrow.size.width > px(0.), "{narrow:?}");
        assert!(narrow.right() <= px(128.));
        let short = cx.debug_bounds("short").unwrap();
        let long = cx.debug_bounds("long").unwrap();
        assert_eq!(short.origin.x, long.origin.x);
        assert_eq!(short.size.width, long.size.width);
        assert!(short.bottom() <= long.origin.y);
    }
}
