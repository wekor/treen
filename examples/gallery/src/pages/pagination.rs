use treen::gpui::*;
use treen::rust_i18n;

use super::{Preview, Variant, variant};
use crate::Gallery;

pub(crate) const USAGE: Variant = example!("usage", treen::Pagination::new("pages").total_pages(5));

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.short", render, |_| {
        r#"treen::Pagination::new("pages").current_page(self.page).total_pages(3)
    .on_page_change(cx.listener(|this, &page, _, cx| {
        this.page = page;
        cx.notify();
    }))"#
    }),
    variant(
        "examples.long",
        render,
        |_| r#"treen::Pagination::new("pages").current_page(5).total_pages(20)"#,
    ),
    variant("examples.page_range", render, |_| {
        r#"use treen::{Pagination, Typography, prelude::*, v_flex};

let page = self.page;
let start = (page - 1) * 10 + 1;
let end = (page * 10).min(24);
v_flex().items_center().gap_3()
    .child(Pagination::new("files").current_page(page).total_pages(3)
        .on_page_change(cx.listener(|this, &page, _, cx| {
            this.page = page;
            cx.notify();
        })))
    .child(Typography::muted(format!("第 {start}–{end} 项，共 24 项")))"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let page = preview.examples.pages[i];
    let pages = treen::Pagination::new(preview.id)
        .current_page(page)
        .total_pages(if i == 1 { 20 } else { 3 })
        .on_page_change(cx.listener(move |this, p: &usize, _, cx| {
            this.examples.pages[i] = *p;
            cx.notify();
        }));
    if i != 2 {
        return pages.into_any_element();
    }
    let range = rust_i18n::t!("file_range", start = (page - 1) * 10 + 1, end = (page * 10).min(24));
    treen::v_flex()
        .items_center()
        .gap_3()
        .child(pages)
        .child(treen::Typography::muted(range.into_owned()))
        .into_any_element()
}
