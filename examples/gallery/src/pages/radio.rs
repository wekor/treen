use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!("usage", treen::Radio::new("photo").checked(true).label("Photo"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"use treen::{Radio, RadioGroup};

RadioGroup::new("files")
    .axis(Axis::Horizontal)
    .child(Radio::new("photo").label("照片").checked(true))
    .child(Radio::new("video").label("视频"))"#
    }),
    variant("examples.disabled", render, |_| {
        r#"use treen::{Radio, RadioGroup};

RadioGroup::new("files")
    .axis(Axis::Horizontal)
    .disabled(true)
    .child(Radio::new("photo").label("照片").checked(true))
    .child(Radio::new("video").label("视频"))"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::RadioGroup::new(preview.id)
        .axis(Axis::Horizontal)
        .accessibility_label(tr("files"))
        .flex()
        .items_center()
        .justify_center()
        .gap(cx.theme().space().sm)
        .selected_id(preview.examples.radio.clone())
        .disabled(i != 0)
        .on_change(cx.listener(|this, id: &ElementId, _, cx| {
            this.examples.radio = id.clone();
            cx.notify();
        }))
        .children(["photo", "video"].map(|k| treen::Radio::new(k).label(tr(k))))
        .into_any_element()
}
