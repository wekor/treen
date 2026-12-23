//! Render header cells, data, placeholders and totals across all table viewports.

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::table as semantics;

use super::layout::{ColumnLayout, EMPTY_ROWS, head_height, scrollbar_height};
use super::{DataTable, Viewport, scrollbar, sort_button};
use crate::{ActiveTheme as _, Empty};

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
        div()
            .flex()
            .items_center()
            .when(column.right, |d| d.justify_end())
            .when(column.center, |d| d.justify_center())
            .gap(cx.theme().space().xxs)
            .child(column.title.clone())
            .child(
                sort_button(("sort", ix), direction)
                    .accessibility_label(crate::tr("common.sort_by").replace("{column}", &column.title))
                    .when_some(direction, |button, descending| {
                        button.aria_description(crate::tr(if descending {
                            "common.descending"
                        } else {
                            "common.ascending"
                        }))
                    })
                    .on_click(move |_, _, cx| sort(id.clone(), cx)),
            )
            .into_any_element()
    }

    fn cell_content(&self, row_ix: usize, col_ix: usize, cx: &mut App) -> AnyElement {
        let column = &self.cols[col_ix];
        if self.shows_skeleton() {
            return if column.title.is_empty() {
                div().into_any_element()
            } else {
                crate::skeleton_bar(relative(0.6), px(12.)).into_any_element()
            };
        }
        let Some(item) = self.items.get(row_ix) else {
            return self.total_cell(col_ix, cx);
        };
        let content = (column.cell)(item, cx);
        match self.row_animation_key.as_ref().and_then(|f| f(item)) {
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

    fn cells(&self, row: Option<usize>, columns: &ColumnLayout, cx: &mut App) -> Div {
        let theme = cx.theme();
        let middle = &columns.middle;
        let rule = theme.border;
        let padding = match self.viewport {
            Viewport::Paged(_) => theme.space().md,
            Viewport::Embedded | Viewport::Fit(_) => theme.space().sm,
        };
        let mut cell = |ix: usize| {
            let col = &self.cols[ix];
            let id = ("column", ix);
            let cell = match row {
                None => semantics::column_header(id, ix),
                Some(_) if self.shows_skeleton() => div().id(id),
                Some(_) => semantics::cell(id, ix),
            }
            .w(columns.widths[ix])
            .flex_none()
            .h_full()
            .min_w_0()
            .px(padding)
            .flex()
            .items_center()
            .when(col.right, |d| d.justify_end())
            .when(col.center, |d| d.justify_center())
            .when(ix + 1 == middle.start, |d| d.border_r_1().border_color(rule))
            .when(ix == middle.end, |d| d.border_l_1().border_color(rule));
            match row {
                None => {
                    let direction = self
                        .sort
                        .as_ref()
                        .and_then(|(key, desc)| (col.sort_id.as_ref() == Some(key)).then_some(*desc));
                    cell.when(!col.title.is_empty(), |d| d.aria_label(col.title.clone()))
                        .when_some(direction, |d, descending| {
                            d.a11y_synthetic_children(move |tree| {
                                tree.parent_node().set_sort_direction(if descending {
                                    accesskit::SortDirection::Descending
                                } else {
                                    accesskit::SortDirection::Ascending
                                });
                            })
                        })
                        .child(self.head_content(ix, direction, cx))
                }
                Some(i) => cell.child(self.cell_content(i, ix, cx)),
            }
        };
        let row = div().size_full().flex();
        if !columns.overflow {
            return row.children(middle.clone().map(cell));
        }
        row.children((0..middle.start).map(&mut cell))
            .child(
                div()
                    .id("scrolling-columns")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.x)
                    .children(middle.clone().map(&mut cell)),
            )
            .children((middle.end..self.cols.len()).map(cell))
    }

    pub(super) fn header(&self, columns: &ColumnLayout, cx: &mut App) -> Stateful<Div> {
        let theme = cx.theme();
        semantics::row("header", 0)
            .flex_none()
            .w_full()
            .h(head_height(theme))
            .text_xs()
            .text_color(theme.muted_foreground)
            .border_b_1()
            .border_color(theme.border)
            .child(self.cells(None, columns, cx))
    }

    pub(super) fn body_row(&self, ix: usize, columns: &ColumnLayout, window: &Window, cx: &mut App) -> Stateful<Div> {
        let theme = cx.theme();
        let item = self.items.get(ix).filter(|_| !self.shows_skeleton());
        let marked = item.is_some_and(|item| self.selection_predicate.as_ref().is_some_and(|f| f(item, cx)));
        let hover = theme.muted.opacity(0.5);
        let id = match (item, &self.row_id) {
            (Some(item), Some(key)) => key(item),
            _ => ("row", ix).into(),
        };
        let row = if self.shows_skeleton() {
            div().id(id)
        } else {
            semantics::row(id, ix + 1)
        };
        let row = row
            .w_full()
            .h(self.row_height(theme))
            .border_b_1()
            .border_color(theme.border)
            .when(item.is_none() && !self.shows_skeleton(), |r| {
                r.font_weight(FontWeight::MEDIUM)
            })
            .when(marked, |r| r.bg(theme.muted).aria_selected(true))
            .when(!marked && item.is_some(), |r| r.hover(move |s| s.bg(hover)))
            .child(self.cells(Some(ix), columns, cx));
        match (item, &self.navigation) {
            (Some(_), Some(nav)) => {
                let click = nav.click.clone();
                let revision = self.revision;
                row.cursor_pointer()
                    .when(ix == nav.active && nav.focus.is_focused(window), |row| {
                        row.aria_active_descendant()
                            .when(window.last_input_was_keyboard(), |row| {
                                // Keep the bottom border from painting over the inset ring.
                                row.border_color(transparent_black()).shadow(crate::focus_ring(cx))
                            })
                    })
                    .on_click(move |_, window, cx| click(ix, revision, window, cx))
            }
            _ => row,
        }
    }

    fn interactive_rows(&mut self, table: Stateful<Div>, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        if self.shows_skeleton() || self.items.is_empty() {
            return table;
        }
        let Some(nav) = &mut self.navigation else {
            return table;
        };
        // Defer until render so a background refresh cannot move an unfocused viewport.
        if nav.reveal && nav.focus.is_focused(window) {
            match &self.viewport {
                Viewport::Embedded => {}
                Viewport::Fit(list) => list.reveal(nav.active),
                Viewport::Paged(page) => page.reveal_row(nav.active),
            }
            nav.reveal = false;
        }
        let rows = cx.weak_entity();
        let revision = self.revision;
        semantics::navigable(table, &nav.focus, move |command, window, cx| {
            let Some(rows) = rows.upgrade() else { return };
            let current = rows.read(cx);
            if current.revision != revision || current.shows_skeleton() {
                return;
            }
            let Some(nav) = &current.navigation else { return };
            let ix = nav.active;
            match command {
                semantics::RowCommand::Activate => (nav.click.clone())(ix, revision, window, cx),
                semantics::RowCommand::Move(step) => {
                    let Some(next) = step.bounded(current.items.len(), Some(ix)) else {
                        return;
                    };
                    rows.update(cx, |table, cx| {
                        if let Some(nav) = &mut table.navigation {
                            nav.active = next;
                            nav.reveal = true;
                            cx.notify();
                        }
                    });
                }
            }
        })
    }

    fn body(&self, columns: ColumnLayout, count: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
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
        y.render(
            "rows",
            count,
            cx.processor(move |this, ix, window, cx| this.body_row(ix, &columns, window, cx)),
        )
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
                table
                    .aria_description(crate::tr("common.loading"))
                    .a11y_synthetic_children(|tree| tree.parent_node().set_busy())
            })
            .relative()
            .w_full()
            .overflow_hidden();
        let table = self.interactive_rows(table, window, cx);
        if matches!(self.viewport, Viewport::Paged(_)) {
            // The parent supplies both dimensions. Resolve pinned columns before painting this frame.
            return table
                .size_full()
                .child(container_query(cx.processor(Self::render_page)));
        }

        let columns = self.columns(cx.theme());
        let overflows = columns.overflow;
        let bar_height = scrollbar_height(overflows);
        let vertical = match &self.viewport {
            Viewport::Fit(y) if count > 0 => Some(y),
            _ => None,
        };
        let bar = overflows.then(|| scrollbar::horizontal(&self.x, columns.leading(), vertical));
        let header = self.header(&columns, cx);
        let body = self.body(columns, count, window, cx);
        let mut table = table
            .when(overflows, |table| table.on_scroll(cx.listener(Self::scroll_pinned)))
            .pb(bar_height)
            .child(crate::measure(&self.room, cx))
            .child(header)
            .child(body)
            .children(bar);
        if let Viewport::Fit(y) = &self.viewport {
            table = table
                .flex()
                .flex_col()
                .h(self.height_for(count, overflows, cx.theme()))
                .max_h_full()
                .when(count > 0, |d| {
                    d.child(scrollbar::vertical(y, head_height(cx.theme()), bar_height))
                });
        }
        table
    }
}
