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
    .item("项目", "Studio", 1)
    .item("大小", "256 MB", 1)"#
    }),
    variant("examples.bordered", render, |_| {
        r#"treen::DescriptionList::horizontal()
    .columns(1)
    .bordered(true)
    .item("项目", "Studio", 1)
    .item("大小", "256 MB", 1)"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::DescriptionList::horizontal()
        .columns(1)
        .bordered(i == 1)
        .item(tr("project"), "Studio", 1)
        .item(tr("size"), "256 MB", 1)
        .into_any_element()
}
