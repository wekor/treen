//! Overview thumbnails and interactive examples share the same page renderers.

use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::theme::ActiveTheme as _;
use treen::{Icon, IconName, ScrollableElement as _, Sizable as _};

use super::{Component, Gallery};
use crate::tr;

impl Gallery {
    fn thumbnail(&self, item: Component, cx: &mut Context<Self>) -> Stateful<Div> {
        let preview = self.examples.render(item, &item.variants()[0], 0, true, cx);
        let t = cx.theme();
        let edge = t.strong_border();
        div()
            .id(("thumbnail", item as usize))
            .relative()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .rounded(t.radius().r14)
            .border_1()
            .border_color(t.border)
            .bg(t.card)
            .text_color(t.card_foreground)
            .hover(move |s| s.border_color(edge))
            .child(
                div()
                    .h(px(42.))
                    .px(t.space().s16)
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(item.title())
                    .child(Icon::new(IconName::ArrowUpRight).small().text_color(t.muted_foreground)),
            )
            .child(
                div()
                    .mx(t.space().s4)
                    .mb(t.space().s4)
                    .px(t.space().s12)
                    .h(px(124.))
                    .rounded(t.radius().r10)
                    .bg(t.muted.opacity(0.48))
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .child(preview),
            )
            .child(
                treen::Pressable::new(("open", item as usize))
                    .absolute()
                    .inset_0()
                    .block_mouse_except_scroll()
                    .rounded(t.radius().r14)
                    .cursor_pointer()
                    .focus_visible(|s| s.shadow(treen::focus_ring(cx)))
                    .accessibility_label(item.title())
                    .on_click(cx.listener(move |this, _, w, cx| this.open(Some(item), w, cx))),
            )
    }

    pub(super) fn content(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let space = cx.theme().space();
        if let Some(page) = self.page {
            return self.detail(page, cx);
        }
        let width = f32::from(window.viewport_size().width - self.sidebar_width(window, cx) - space.s32 * 2.);
        let columns = ((width + 16.) / 260.).floor().clamp(2., 5.) as usize;
        let grid = div()
            .flex()
            .flex_col()
            .gap(space.s16)
            .pb(space.s32)
            .children(self.filtered.chunks(columns).map(|row| {
                div()
                    .w_full()
                    .flex()
                    .gap(space.s16)
                    .flex_none()
                    .children(row.iter().map(|&item| self.thumbnail(item, cx)))
                    .children((row.len()..columns).map(|_| div().flex_1().min_w_0()))
            }))
            .when(self.filtered.is_empty(), |grid| {
                grid.child(div().pt(space.s32).child(treen::Empty::new(tr("no_results"))))
            });
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .flex_1()
            .h_full()
            .gap(space.s24)
            .child(div().px(space.s32).child(self.header(cx)))
            .child(
                div()
                    .id("viewport")
                    .flex_1()
                    .min_h_0()
                    .px(space.s32)
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.overview)
                    .child(grid)
                    .vertical_scrollbar(&self.overview),
            )
    }
}
