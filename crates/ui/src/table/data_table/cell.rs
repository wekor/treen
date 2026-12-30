//! Shared cell styling and identity for table headers, data, totals and placeholders.

use gpui::prelude::FluentBuilder;
use gpui::*;
use treen_base::table as semantics;

use super::{Column, layout::ColumnLayout};

// Switching accessibility on must not change the identity of nested controls.
fn column_id(index: usize) -> ElementId {
    ("column", index).into()
}

pub(super) struct CellStyle<'a, T, K> {
    pub(super) index: usize,
    pub(super) column: &'a Column<T, K>,
    pub(super) layout: &'a ColumnLayout,
    pub(super) padding: Pixels,
    pub(super) rule: Hsla,
    pub(super) semantic: bool,
}

impl<T, K> CellStyle<'_, T, K> {
    fn apply<E: Styled + FluentBuilder>(&self, cell: E) -> E {
        let width = self.layout.width(self.index..self.index + 1);
        let leading_edge = self.index + 1 == self.layout.middle.start;
        let trailing_edge = self.index == self.layout.middle.end;
        // Padding and the pinned divider must fit inside the same width as the spacer.
        let divider = if leading_edge || trailing_edge {
            px(1.).min(width)
        } else {
            Pixels::ZERO
        };
        cell.w(width)
            .flex_none()
            .h_full()
            .min_w_0()
            .px(self.padding.min((width - divider) / 2.))
            .flex()
            .items_center()
            .when(self.column.right, |d| d.justify_end())
            .when(self.column.center, |d| d.justify_center())
            .when(leading_edge, |d| d.border_r(divider).border_color(self.rule))
            .when(trailing_edge, |d| d.border_l(divider).border_color(self.rule))
    }

    fn frame(self, inner: Div) -> AnyElement {
        CellFrame {
            column: self.index,
            inner: self.apply(inner),
        }
        .into_any_element()
    }

    pub(super) fn header(self, content: AnyElement, direction: Option<bool>) -> AnyElement {
        if !self.semantic {
            return self.frame(div().child(content));
        }
        let title = &self.column.title;
        self.apply(semantics::column_header(column_id(self.index), self.index))
            .when(!title.is_empty(), |d| d.aria_label(title.clone()))
            .when_some(direction, semantics::sorted)
            .child(content)
            .into_any_element()
    }

    pub(super) fn body(self, content: AnyElement) -> AnyElement {
        if self.semantic {
            self.apply(semantics::cell(column_id(self.index), self.index))
                .child(content)
                .into_any_element()
        } else {
            self.frame(div().child(content))
        }
    }

    pub(super) fn skeleton(self) -> AnyElement {
        let inner = div().when(!self.column.title.is_empty(), |d| {
            d.child(crate::skeleton_bar(relative(0.6), px(12.)))
        });
        self.frame(inner)
    }
}

// The frame has no interaction of its own. Keep the column namespace for
// controls inside it without allocating persistent element state for the frame.
struct CellFrame {
    column: usize,
    inner: Div,
}

impl Element for CellFrame {
    type RequestLayoutState = <Div as Element>::RequestLayoutState;
    type PrepaintState = <Div as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        window.with_element_namespace(column_id(self.column), |w| {
            self.inner.request_layout(id, inspector, w, cx)
        })
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        window.with_element_namespace(column_id(self.column), |w| {
            self.inner.prepaint(id, inspector, bounds, layout, w, cx)
        })
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        state: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_element_namespace(column_id(self.column), |w| {
            self.inner.paint(id, inspector, bounds, layout, state, w, cx)
        });
    }
}
