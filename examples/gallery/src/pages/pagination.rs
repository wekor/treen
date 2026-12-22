use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::Gallery;

pub(crate) const USAGE: Variant = example!("usage", treen::Pagination::new("pages").total_pages(5));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.short",
        render,
        |_| r#"treen::Pagination::new("pages").current_page(1).total_pages(3)"#,
    ),
    variant(
        "examples.long",
        render,
        |_| r#"treen::Pagination::new("pages").current_page(1).total_pages(20)"#,
    ),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::Pagination::new(preview.id)
        .current_page(preview.examples.pages[i])
        .total_pages(if i == 0 { 3 } else { 20 })
        .on_page_change(cx.listener(move |this, p: &usize, _, cx| {
            this.examples.pages[i] = *p;
            cx.notify();
        }))
        .into_any_element()
}
