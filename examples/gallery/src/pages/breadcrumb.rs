use treen::gpui::*;

use super::{Preview, Variant, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!(
    "usage",
    treen::Breadcrumb::new().child(treen::BreadcrumbItem::new("Home"))
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"use treen::{Breadcrumb, BreadcrumbItem};

Breadcrumb::new()
    .child(BreadcrumbItem::new("项目"))
    .child(BreadcrumbItem::new("海岸图鉴"))"#
    }),
    variant("examples.nested", render, |_| {
        r#"use treen::{Breadcrumb, BreadcrumbItem};

Breadcrumb::new()
    .child(BreadcrumbItem::new("项目"))
    .child(BreadcrumbItem::new("海岸图鉴"))
    .child(BreadcrumbItem::new("文件"))"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::Breadcrumb::new()
        .id((preview.id, i))
        .children(
            ["project", "coastal_atlas", "files"]
                .into_iter()
                .take(2 + i)
                .map(|k| treen::BreadcrumbItem::new(tr(k)).on_click(move |_, w, cx| note(tr(k), w, cx))),
        )
        .into_any_element()
}
