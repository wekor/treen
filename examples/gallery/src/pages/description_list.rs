use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!(
    "usage",
    treen::DescriptionList::horizontal().item("Project", "Studio", 1)
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"treen::DescriptionList::horizontal()
    .columns(1)
    .bordered(false)
    .item("格式", "PNG", 1)
    .item("分辨率", "480 × 270", 1)
    .item("大小", "57 KB", 1)"#
    }),
    variant("examples.bordered", render, |_| {
        r#"treen::DescriptionList::horizontal()
    .columns(1)
    .bordered(true)
    .item("格式", "PNG", 1)
    .item("分辨率", "480 × 270", 1)
    .item("大小", "57 KB", 1)"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::DescriptionList::horizontal()
        .columns(1)
        .bordered(i == 1)
        .item(tr("file_format"), "PNG", 1)
        .item(tr("resolution"), "480 × 270", 1)
        .item(tr("size"), "57 KB", 1)
        .into_any_element()
}
