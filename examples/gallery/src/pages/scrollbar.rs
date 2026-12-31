use treen::IconName;
use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::{Preview, Variant, variant};
use crate::Gallery;

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| scroll_preview(0, &p.examples.usage_scroll, cx).into_any_element(),
    |_| {
        r#"use treen::ScrollableElement as _;

let scroll = ScrollHandle::new();
let content = div().children((1..=30).map(|n| div().child(n.to_string())));
div().relative().h(px(108.))
    .child(div().id("list").size_full()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(&scroll).child(content))
    .vertical_scrollbar(&scroll)"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.vertical", render, |_| {
        r#"let scroll = ScrollHandle::new();
let content = div()
    .children((1..=12).map(|i| div().h(px(32.)).child(format!("DV-{i:02}"))));
div().relative().h(px(108.))
    .child(div().id("items").size_full()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(&scroll).child(content))
    .child(treen::Scrollbar::vertical(&scroll))"#
    }),
    variant("examples.horizontal", render, |_| {
        r#"let scroll = ScrollHandle::new();
let content = div().flex().w(px(780.))
    .children((1..=10).map(|i| div().flex_none().w(px(76.)).child(format!("DV-{i:02}"))));
div().relative().max_w(px(312.)).h(px(108.))
    .child(div().id("items").size_full()
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(&scroll).child(content))
    .child(treen::Scrollbar::horizontal(&scroll))"#
    }),
    variant("examples.both_axes", render, |_| {
        r#"let scroll = ScrollHandle::new();
let content = div().w(px(800.))
    .children((1..=30).map(|i| div().child(format!("DV-{i:02}"))));
div().relative().max_w(px(312.)).h(px(108.))
    .child(div().id("items").size_full()
        .overflow_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(&scroll).child(content))
    .child(treen::Scrollbar::both(&scroll))"#
    }),
    variant("examples.auto_hide", render, |_| {
        r#"let scroll = ScrollHandle::new();
let content = div()
    .children((1..=12).map(|i| div().h(px(32.)).child(format!("DV-{i:02}"))));
div().relative().h(px(108.))
    .child(div().id("items").size_full()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(&scroll).child(content))
    .child(treen::Scrollbar::vertical(&scroll).auto_hide(true))"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    scroll_preview(i, &preview.examples.scroll[i], cx).into_any_element()
}

fn scroll_preview(index: usize, handle: &ScrollHandle, cx: &App) -> impl IntoElement {
    let t = cx.theme();
    let muted = t.muted_foreground;
    let viewport = div()
        .id("viewport")
        .size_full()
        .track_scroll(handle)
        .restrict_scroll_to_axis();
    let (content, bar) = if index == 1 {
        let files = div()
            .flex()
            .items_center()
            .w(px(780.))
            .h_full()
            .px(t.space().s8)
            .pb(t.space().s8)
            .children((1..=10).map(|n| {
                div()
                    .flex_none()
                    .w(px(76.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(t.space().s4)
                    .child(treen::Icon::new(IconName::Folder).text_color(muted))
                    .child(format!("DV-{n:02}"))
            }));
        (
            viewport.overflow_x_scroll().child(files),
            treen::Scrollbar::horizontal(handle),
        )
    } else {
        let wide = index == 2;
        let rows = div()
            .flex()
            .flex_col()
            .p(t.space().s4)
            .pr(t.space().s16)
            .when(wide, |d| d.w(px(456.)).pr(t.space().s4).py(px(2.)))
            .children((1..=12).map(|n| {
                let row = div()
                    .flex()
                    .items_center()
                    .h(px(if wide { 30. } else { 32. }))
                    .px(t.space().s8)
                    .gap(t.space().s8)
                    .rounded(t.radius().r6)
                    .when(n % 2 == 1, |d| d.bg(t.muted.opacity(0.55)));
                let name = format!("DV-{n:02}");
                if index == 0 {
                    return row.child(name);
                }
                row.child(treen::Icon::new(IconName::Folder).text_color(muted))
                    .child(
                        div()
                            .when(wide, |d| d.w(px(96.)))
                            .when(!wide, |d| d.flex_1())
                            .child(name),
                    )
                    .when(wide, |d| {
                        d.child(div().flex_1().text_color(muted).child(format!("2026-03-{n:02}")))
                    })
                    .child(div().text_color(muted).child(format!("{} MB", 16 + n * 4)))
            }));
        let bar = if wide {
            treen::Scrollbar::both(handle)
        } else {
            treen::Scrollbar::vertical(handle)
        };
        (
            viewport
                .overflow_y_scroll()
                .when(wide, |d| {
                    d.overflow_x_scroll()
                        .absolute()
                        .inset_0()
                        .w_auto()
                        .h_auto()
                        .right(t.space().s16)
                        .bottom(t.space().s12)
                })
                .child(rows),
            bar,
        )
    };
    let scroll = handle.clone();
    let previous = std::cell::Cell::new(scroll.offset().y);
    div()
        .on_scroll(move |_, _, cx| {
            // GPUI clamps offsets at prepaint. Only consume vertical movement the preview can display.
            let y = scroll.offset().y;
            let min = -scroll.max_offset().y;
            if previous.replace(y).clamp(min, px(0.)) != y.clamp(min, px(0.)) {
                cx.stop_propagation();
            }
        })
        .relative()
        .w_full()
        .max_w(px(312.))
        .h(px(108.))
        .text_sm()
        .rounded(t.radius().r8)
        .border_1()
        .border_color(t.border)
        .overflow_hidden()
        .child(content)
        .child(bar.auto_hide(index == 3))
}
