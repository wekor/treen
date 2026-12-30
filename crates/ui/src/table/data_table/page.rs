//! Paged tables scroll their header and body in one viewport above the pager.

use crate::ActiveTheme as _;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::VirtualList;

use super::layout::scrollbar_height;
use super::{DataTable, Viewport, scrollbar};

pub(super) struct Page {
    index: Option<usize>,
    y: VirtualList,
}

impl Page {
    pub(super) fn new(row_height: Pixels) -> Self {
        Self {
            index: None,
            y: VirtualList::measured(row_height),
        }
    }

    pub(super) fn reveal_row(&self, index: usize) {
        // The header is the first item in the paged viewport.
        self.y.reveal(index + 1);
    }

    pub(super) fn show_page(&mut self, index: usize) {
        if self.index.replace(index) != Some(index) {
            self.y.scroll_to_top();
        }
    }
}

impl<T: 'static, K: Clone + PartialEq + 'static> DataTable<T, K> {
    pub(super) fn render_page(&mut self, size: Size<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Viewport::Paged(page) = &self.viewport else {
            return div();
        };
        let theme = cx.theme();
        let inset = theme.space().s8;
        self.room = (size.width - inset * 2.).max(px(0.));
        if self.room <= Pixels::ZERO || size.height <= Pixels::ZERO {
            return div();
        }
        page.y.set_estimated_height(self.row_height(theme));
        let count = self.rendered_row_count();
        let mut columns = self.columns(theme);
        columns.retain_focus(&mut self.cell_focus, window, cx);
        let horizontal = columns.overflow;
        let leading = columns.leading() + inset;
        let bottom = scrollbar_height(horizontal);
        // Row zero scrolls with the body. An empty page still has a single, taller placeholder.
        let list = page.y.render(
            "page-rows",
            1 + count.max(1),
            cx.processor(move |rows, index, window, cx| match index {
                0 => rows.header(&columns, window, cx).into_any_element(),
                _ if count == 0 => rows.empty_body(cx).into_any_element(),
                _ => rows.body_row(index - 1, &columns, window, cx).into_any_element(),
            }),
        );

        div()
            .relative()
            .size_full()
            .px(inset)
            .pb(bottom)
            .child(list.size_full())
            .child(scrollbar::vertical(&page.y, px(0.), bottom))
            .when(horizontal, |d| {
                d.on_scroll(cx.listener(Self::scroll_pinned))
                    .child(scrollbar::horizontal(&self.x, leading, Some(&page.y)))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Viewport;
    use crate::table::{self, Column};
    use gpui::{
        App, HeadlessAppContext, InputEvent as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
        MouseUpEvent, NoopTextSystem, Window, div, point, px, size,
    };
    use std::{cell::RefCell, rc::Rc, sync::Arc};

    fn draw(window: &mut Window, cx: &mut App) {
        window.refresh();
        window.draw(cx).clear(cx);
    }

    fn wheel(window: &mut Window, cx: &mut App, x: f32, dx: f32, dy: f32) {
        crate::tests::dispatch_swipe(point(px(x), px(80.)), dx, dy, window, cx);
        draw(window, cx);
    }

    fn drag(window: &mut Window, cx: &mut App, from: (f32, f32), to: (f32, f32)) {
        let start = point(px(from.0), px(from.1));
        let end = point(px(to.0), px(to.1));
        window.dispatch_event(
            MouseDownEvent {
                position: start,
                button: MouseButton::Left,
                click_count: 1,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        draw(window, cx);
        window.dispatch_event(
            MouseMoveEvent {
                position: end,
                pressed_button: Some(MouseButton::Left),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        draw(window, cx);
        window.dispatch_event(
            MouseUpEvent {
                position: end,
                button: MouseButton::Left,
                click_count: 1,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        draw(window, cx);
    }

    #[test]
    fn an_empty_page_reflows_on_the_first_draw_at_each_container_width() {
        use crate::ActiveTheme as _;
        use gpui::{Context, Entity, ParentElement as _, Pixels, Render, Styled as _};

        struct Host {
            table: Entity<table::DataTable<usize>>,
            width: Pixels,
        }

        impl Render for Host {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().w(self.width).h(px(200.)).child(self.table.clone())
            }
        }

        let mut app = crate::tests::themed_app();
        let (host, cx) = app.add_window_view(|_, cx| {
            let table = table::new(
                vec![
                    Column::new("ID", 120., |_, _| div().into_any_element()),
                    Column::new("Name", 300., |_, _| div().into_any_element()),
                ],
                ("Empty", None),
                cx,
            );
            table::set_paged(&table, cx);
            Host { table, width: px(640.) }
        });
        cx.update(|w, cx| {
            for (width, overflow) in [(640., false), (320., true), (640., false)] {
                host.update(cx, |host, cx| {
                    host.width = px(width);
                    cx.notify();
                });
                draw(w, cx);
                let table = host.read(cx).table.read(cx);
                let Viewport::Paged(page) = &table.viewport else {
                    unreachable!()
                };
                let bounds = page.y.scroll().bounds();
                assert_eq!(bounds.size.width, px(width) - cx.theme().space().s8 * 2.);
                assert_eq!(bounds.size.height, px(200.) - super::scrollbar_height(overflow));
            }
        });
    }

    #[test]
    fn changing_density_replaces_offscreen_estimates_for_an_open_page() {
        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        let window = app
            .open_window(size(px(360.), px(240.)), |_, cx| {
                let table = table::new(
                    vec![Column::new("ID", px(120.), |_: &usize, _| div().into_any_element())],
                    ("Empty", None),
                    cx,
                );
                table::set_paged(&table, cx);
                table::set_page_rows(&table, 1, (0..100_000).collect(), cx);
                table
            })
            .unwrap();
        let table = app.update(|cx| window.root(cx).unwrap());
        app.update_window(window.into(), |_, w, cx| {
            let Viewport::Paged(page) = &table.read(cx).viewport else {
                unreachable!()
            };
            let scroll = page.y.scroll();
            draw(w, cx);
            let extent = || scroll.max_offset().y + scroll.bounds().size.height;
            assert_eq!(extent(), px(5_000_040.));
            table::set_compact(&table, cx);
            draw(w, cx);
            assert_eq!(extent(), px(3_600_040.));
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.metrics.table_compact_row_height = px(44.);
            config.tokens.metrics.table_header_height = px(52.);
            config.resolve().unwrap().install(cx);
            draw(w, cx);
            assert_eq!(extent(), px(4_400_052.));

            wheel(w, cx, 120., 0., -500.);
            let treen_base::ScrollTarget::List(state) = &scroll else {
                unreachable!()
            };
            let before = state.logical_scroll_top();
            assert!(before.item_ix > 1);
            treen_theme::init(cx);
            draw(w, cx);
            let after = state.logical_scroll_top();
            assert_eq!(after.item_ix, before.item_ix);
            assert_eq!(after.offset_in_item, before.offset_in_item);
        })
        .unwrap();
    }

    #[test]
    fn paged_rows_share_one_horizontal_offset_and_only_reset_vertical_position_on_page_change() {
        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        app.update(|cx| {
            treen_theme::init(cx);
            cx.set_reduce_motion(true);
        });
        let rendered = Rc::new(RefCell::new(Vec::new()));
        let seen = rendered.clone();
        let mut table = None;
        let window = app
            .open_window(size(px(520.), px(240.)), |_, cx| {
                let rows = table::new(
                    vec![
                        Column::new("Pinned", 120., move |i: &usize, _| {
                            seen.borrow_mut().push(*i);
                            div().into_any_element()
                        }),
                        Column::new("Middle", 600., |_, _| div().into_any_element()),
                        Column::new("Action", 72., |_, _| div().into_any_element()).pinned(),
                    ],
                    ("Empty", None),
                    cx,
                );
                table::set_paged(&rows, cx);
                table::set_page_rows(&rows, 1, (0..100_000).collect(), cx);
                table = Some(rows.clone());
                rows
            })
            .unwrap();
        let table = table.unwrap();
        app.update_window(window.into(), |_, w, cx| {
            // Neither a cold start nor a previously wider viewport should need a second draw.
            let x = table.read(cx).x.clone();
            for stale in [px(0.), px(1200.)] {
                table.update(cx, |t, _| t.room = stale);
                rendered.borrow_mut().clear();
                draw(w, cx);
                assert!(x.max_offset().x > px(100.));
                assert!(x.bounds().left() >= px(120.));
            }
            let Viewport::Paged(page) = &table.read(cx).viewport else {
                unreachable!()
            };
            let y = page.y.scroll();
            assert_eq!(*rendered.borrow(), [0, 1, 2, 3]);
            assert!(x.max_offset().x > px(100.));
            assert_eq!(y.max_offset().y, px(5_000_040.) - y.bounds().size.height);

            wheel(w, cx, 40., -30., -2.);
            assert_eq!(x.offset().x, px(-30.));
            assert_eq!(y.offset().y, px(0.));
            wheel(w, cx, 200., -40., -2.);
            assert_eq!(x.offset().x, px(-70.));
            assert_eq!(y.offset().y, px(0.));
            rendered.borrow_mut().clear();
            wheel(w, cx, 200., 0., -140.);
            assert_eq!(*rendered.borrow(), [2, 3, 4, 5, 6]);
            assert_eq!(x.offset().x, px(-70.));
            assert_eq!(y.offset().y, px(-140.));

            drag(w, cx, (210., 233.), (580., 260.));
            assert_eq!(x.offset().x, -x.max_offset().x);
            assert_eq!(y.offset().y, px(-140.));
            drag(w, cx, (514., 18.), (560., 270.));
            assert_eq!(y.offset().y, -y.max_offset().y);
            assert_eq!(rendered.borrow().last(), Some(&99_999));

            table::set_paged(&table, cx);
            rendered.borrow_mut().clear();
            table::set_page_rows(&table, 1, (0..100_000).collect(), cx);
            draw(w, cx);
            assert_eq!(rendered.borrow().last(), Some(&99_999));
            assert_eq!(y.offset().y, -y.max_offset().y);
            table::set_page_rows(&table, 2, (100_000..100_020).collect(), cx);
            draw(w, cx);
            assert_eq!(y.offset().y, px(0.));
            assert!(y.max_offset().y > px(0.));
            assert_eq!(x.offset().x, -x.max_offset().x);
            wheel(w, cx, 200., 0., -140.);
            assert_eq!(y.offset().y, px(-140.));
            table::set_page_rows(&table, 2, vec![100_000], cx);
            draw(w, cx);
            assert_eq!(y.offset().y, px(0.));
            assert_eq!(y.max_offset().y, px(0.));
            assert_eq!(x.offset().x, -x.max_offset().x);
        })
        .unwrap();
    }
}
