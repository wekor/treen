//! Render header cells, data, placeholders and totals across all table viewports.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::table as semantics;

use super::cell::CellStyle;
use super::layout::{ColumnLayout, EMPTY_ROWS, head_height, scrollbar_height};
use super::{DataTable, Viewport, actions::sort_icon, scrollbar};
use crate::{ActiveTheme as _, Button, ButtonVariants as _, Empty, Icon, Sizable as _};

enum Row<'a, T> {
    Header,
    Data { item: &'a T, animation: Option<u64> },
    Skeleton,
    Total,
}

impl<T: 'static, K: Clone + PartialEq + 'static> DataTable<T, K> {
    fn head_content(&self, ix: usize, direction: Option<bool>, cx: &mut App) -> AnyElement {
        let column = &self.cols[ix];
        if let Some(head) = &column.head {
            return head(cx);
        }
        let (Some(sort), Some(id)) = (&self.on_sort, &column.sort_id) else {
            return column.title.clone().into_any_element();
        };
        let sort = sort.clone();
        let id = id.clone();
        let theme = cx.theme();
        Button::new(("sort", ix))
            .ghost()
            .xsmall()
            .px_0()
            .min_w_0()
            .max_w_full()
            .text_xs()
            .font_weight(FontWeight::NORMAL)
            .text_color(theme.muted_foreground)
            .gap(theme.space().s2)
            .label(column.title.clone())
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(theme.controls().xs.height)
                    .child(Icon::new(sort_icon(direction)).xsmall()),
            )
            .accessibility_label(crate::tr("common.sort_by").replace("{column}", &column.title))
            .when_some(direction, |button, descending| {
                button.aria_description(crate::tr(if descending {
                    "common.descending"
                } else {
                    "common.ascending"
                }))
            })
            .on_click(move |_, _, cx| sort(id.clone(), cx))
            .into_any_element()
    }

    fn cell_content(&self, item: &T, col_ix: usize, animation: Option<u64>, cx: &mut App) -> AnyElement {
        let column = &self.cols[col_ix];
        let content = (column.cell)(item, cx);
        match animation {
            // Match the cell alignment during entry so actions stay in place when the animation ends.
            Some(n) => {
                let motion = cx.theme().motion_tokens();
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .items_center()
                    .when(column.right, |d| d.justify_end())
                    .when(column.center, |d| d.justify_center())
                    .child(content)
                    .with_animation(
                        // The row and column already scope this animation's global element ID.
                        ("pop", n),
                        Animation::new(motion.duration_enter).with_easing(motion.easing_overshoot),
                        crate::animation::fade_slide(px(8.)),
                    )
                    .into_any_element()
            }
            None => content,
        }
    }

    fn total_cell(&self, ix: usize, cx: &mut App) -> AnyElement {
        let column = &self.cols[ix];
        match (&self.total, ix) {
            (Some((label, _)), 0) => crate::text_label("total", label.clone()).into_any_element(),
            (Some((_, item)), _) if column.in_total => (column.cell)(item, cx),
            _ => div().into_any_element(),
        }
    }

    fn cells(
        &self,
        row: Stateful<Div>,
        content: Row<'_, T>,
        columns: &ColumnLayout,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let middle = &columns.middle;
        let rule = theme.border;
        let padding = match self.viewport {
            Viewport::Paged(_) => theme.space().s12,
            Viewport::Embedded | Viewport::Fit(_) => theme.space().s8,
        };
        let scope = if matches!(content, Row::Skeleton) {
            None
        } else {
            self.cell_focus.row_scope(&row, window, cx)
        };
        let focused = scope.as_ref().is_some_and(|handle| handle.contains_focused(window, cx));
        let semantic = window.is_a11y_active() || window.is_inspector_picking(cx);
        let mut cell = |ix: usize| {
            let col = &self.cols[ix];
            let style = CellStyle {
                index: ix,
                column: col,
                layout: columns,
                padding,
                rule,
                semantic,
            };
            match content {
                Row::Header => {
                    let direction = self
                        .sort
                        .as_ref()
                        .and_then(|(key, desc)| (col.sort_id.as_ref() == Some(key)).then_some(*desc));
                    style.header(self.head_content(ix, direction, cx), direction)
                }
                Row::Data { item, animation } => style.body(self.cell_content(item, ix, animation, cx)),
                Row::Total => style.body(self.total_cell(ix, cx)),
                Row::Skeleton => style.skeleton(),
            }
        };
        let row = row.flex();
        if !columns.overflow {
            return row.children(middle.clone().map(cell));
        }
        let mut strip = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .when_some(scope, |d, scope| {
                d.on_children_prepainted(move |_, w, cx| w.set_focus_handle(&scope, cx))
            })
            .id("scrolling-columns")
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.x);
        let row = row.children((0..middle.start).map(&mut cell));
        if focused {
            strip = strip.children(middle.clone().map(&mut cell));
        } else {
            let mut end = middle.start;
            for range in columns.ranges() {
                let before = columns.width(end..range.start);
                end = range.end;
                strip = strip
                    .when(before > Pixels::ZERO, |d| d.child(div().flex_none().w(before)))
                    .children(range.map(&mut cell));
            }
            let after = columns.width(end..middle.end);
            strip = strip.when(after > Pixels::ZERO, |d| d.child(div().flex_none().w(after)));
        }
        row.child(strip).children((middle.end..self.cols.len()).map(cell))
    }

    pub(super) fn header(&self, columns: &ColumnLayout, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let theme = cx.theme();
        let row = semantics::row("header", 0)
            .flex_none()
            .w_full()
            .h(head_height(theme))
            .text_xs()
            .text_color(theme.muted_foreground)
            .border_b_1()
            .border_color(theme.border);
        self.cells(row, Row::Header, columns, window, cx)
    }

    pub(super) fn body_row(
        &self,
        ix: usize,
        columns: &ColumnLayout,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let loading = self.shows_skeleton();
        let item = self.items.get(ix).filter(|_| !loading);
        let content = match item {
            Some(item) => Row::Data {
                item,
                animation: self.row_animation_key.as_ref().and_then(|key| key(item)),
            },
            None if loading => Row::Skeleton,
            None => Row::Total,
        };
        let marked = item.is_some_and(|item| self.selection_predicate.as_ref().is_some_and(|f| f(item, cx)));
        let hover = theme.muted.opacity(0.5);
        let id = match (item, &self.row_id) {
            (Some(item), Some(key)) => key(item),
            (Some(_), None) => self.positional_rows.item_id(ix),
            (None, _) => ("row", ix).into(),
        };
        let row = if loading {
            div().id(id)
        } else {
            semantics::row(id, ix + 1)
        };
        let row = row
            .w_full()
            .h(self.row_height(theme))
            .border_b_1()
            .border_color(theme.border)
            .when(matches!(content, Row::Total), |r| r.font_weight(FontWeight::MEDIUM))
            .when(marked, |r| r.bg(theme.muted).aria_selected(true))
            .when(!marked && item.is_some(), |r| r.hover(move |s| s.bg(hover)));
        let row = match (item, &self.navigation) {
            (Some(_), Some(nav)) => nav.bind_row(row.cursor_pointer(), ix, window, |row| {
                // Keep the bottom border from painting over the inset ring.
                row.border_color(transparent_black()).shadow(crate::focus_ring(cx))
            }),
            _ => row,
        };
        self.cells(row, content, columns, window, cx)
    }

    fn interactive_rows(&mut self, table: Stateful<Div>, window: &Window) -> Stateful<Div> {
        if self.shows_skeleton() || self.items.is_empty() {
            return table;
        }
        let Some(nav) = &mut self.navigation else {
            return table;
        };
        if let Some(index) = nav.take_reveal(window) {
            match &self.viewport {
                Viewport::Embedded => {}
                Viewport::Fit(list) => list.reveal(index),
                Viewport::Paged(page) => page.reveal_row(index),
            }
        }
        nav.bind(table)
    }

    fn render_rows(&mut self, size: Size<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.room != size.width {
            let previous = self.content_height(cx);
            self.room = size.width;
            // Only a change in the scrollbar's presence affects the parent layout.
            if previous != self.content_height(cx) {
                let id = cx.entity_id();
                cx.defer(move |cx| cx.notify(id));
            }
        }
        if self.room <= Pixels::ZERO || size.height <= Pixels::ZERO {
            return div();
        }
        let count = self.rendered_row_count();
        let mut columns = self.columns(cx.theme());
        columns.retain_focus(&mut self.cell_focus, window, cx);
        let overflows = columns.overflow;
        let bar_height = scrollbar_height(overflows);
        let vertical = match &self.viewport {
            Viewport::Fit(y) if count > 0 => Some(y),
            _ => None,
        };
        let bar = overflows.then(|| scrollbar::horizontal(&self.x, columns.leading(), vertical));
        let header = self.header(&columns, window, cx);
        let body = self.body(columns, count, window, cx);
        let mut table = div()
            .relative()
            .size_full()
            .when(overflows, |table| table.on_scroll(cx.listener(Self::scroll_pinned)))
            .pb(bar_height)
            .child(header)
            .child(body)
            .children(bar);
        if let Viewport::Fit(y) = &self.viewport {
            table = table.flex().flex_col().when(count > 0, |d| {
                d.child(scrollbar::vertical(y, head_height(cx.theme()), bar_height))
            });
        }
        table
    }

    fn body(&self, columns: ColumnLayout, count: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if count == 0 {
            return self.empty_body(cx).into_any_element();
        }
        // An embedded table contributes its full height to its parent page. Only a table
        // with its own bounded viewport can use a virtual list without stealing page scroll.
        let Viewport::Fit(y) = &self.viewport else {
            return div()
                .id("rows")
                .w_full()
                .children((0..count).map(|ix| self.body_row(ix, &columns, window, cx)))
                .into_any_element();
        };
        // GPUI measures a uniform row during layout. Only create cells for rows that reach prepaint.
        let height = self.row_height(cx.theme());
        let render = Rc::new(cx.processor(move |this, ix, window, cx| this.body_row(ix, &columns, window, cx)));
        y.render("rows", count, move |ix, _, _| {
            let render = render.clone();
            container_query(move |_, window, cx| render(ix, window, cx)).h(height)
        })
        .w_full()
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    pub(super) fn empty_body(&self, cx: &App) -> Div {
        let (line, hint) = self.empty.clone();
        div()
            .h(self.row_height(cx.theme()) * EMPTY_ROWS as f32)
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .child(Empty::new(line).when_some(hint, Empty::description))
    }

    /// The middle viewport already handles its own horizontal deltas. Only
    /// forward gestures over pinned cells so a swipe is never applied twice.
    pub(super) fn scroll_pinned(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mut delta = event.delta.pixel_delta(window.line_height());
        if event.delta.precise() {
            self.swipe.filter(&mut delta, event.touch_phase);
        }
        if delta.x.abs() <= delta.y.abs() {
            return;
        }
        cx.stop_propagation();
        let viewport = self.x.bounds();
        if (viewport.left()..viewport.right()).contains(&event.position.x) {
            return;
        }
        let current = self.x.offset();
        let x = (current.x + delta.x).clamp(-self.x.max_offset().x, px(0.));
        if x != current.x {
            self.x.set_offset(point(x, current.y));
            cx.notify();
        }
    }
}

impl<T: 'static, K: Clone + PartialEq + 'static> Render for DataTable<T, K> {
    /// Every viewport uses the same columns, table semantics and horizontal gesture handling.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.skeleton_requested.replace(false) {
            self.skeleton_rows.set(0);
        }
        let count = self.rendered_row_count();
        let loading = self.shows_skeleton();
        let row_count = if loading { 1 } else { count + 1 };
        let table = semantics::table("data-table", row_count, self.cols.len())
            .when(loading && window.is_a11y_active(), |table| {
                semantics::loading(table, crate::tr("common.loading"))
            })
            .relative()
            .w_full()
            .overflow_hidden();
        let table = self.interactive_rows(table, window);
        if matches!(self.viewport, Viewport::Paged(_)) {
            // The parent supplies both dimensions. Resolve pinned columns before painting this frame.
            return table
                .size_full()
                .child(container_query(cx.processor(Self::render_page)));
        }

        table
            .h(self.content_height(cx))
            .when(matches!(self.viewport, Viewport::Fit(_)), |d| d.max_h_full())
            .child(container_query(cx.processor(Self::render_rows)))
    }
}
