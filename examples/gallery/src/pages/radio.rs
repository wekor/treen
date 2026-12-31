use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!("usage", treen::Radio::new("photo").checked(true).label("Photo"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"RadioGroup::new("media").axis(Axis::Horizontal)
    .accessibility_label("导出内容").selected_id(self.media.clone())
    .child(Radio::new("photo").label("照片"))
    .child(Radio::new("video").label("视频"))
    .on_change(cx.listener(|this, id: &ElementId, _, cx| {
        this.media = id.clone();
        cx.notify();
    }))"#
    }),
    variant("examples.disabled", render, |_| {
        r#"use treen::{Radio, RadioGroup, gpui::Axis};

RadioGroup::new("files")
    .axis(Axis::Horizontal)
    .disabled(true)
    .child(Radio::new("photo").label("照片").checked(true))
    .child(Radio::new("video").label("视频"))"#
    }),
    variant("examples.with_description", render, |_| {
        r#"use treen::{Radio, RadioGroup, form_field, gpui::{Axis, ElementId}, prelude::*};

let options = RadioGroup::new("media").axis(Axis::Horizontal)
    .accessibility_label("导出内容").selected_id(self.media.clone())
    .child(Radio::new("photo").label("照片"))
    .child(Radio::new("video").label("视频"))
    .on_change(cx.listener(|this, id: &ElementId, _, cx| {
        this.media = id.clone();
        cx.notify();
    }));
let hint = if self.media == "photo".into() {
    "照片将导出为 JPEG 文件。"
} else {
    "视频将导出为 MP4 文件。"
};
form_field("导出内容", options).description(hint)"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let options = treen::RadioGroup::new(preview.id)
        .axis(Axis::Horizontal)
        .accessibility_label(tr("media_type"))
        .flex()
        .items_center()
        .gap(cx.theme().space().s16)
        .selected_id(preview.examples.radio[i].clone())
        .disabled(i == 1)
        .on_change(cx.listener(move |this, id: &ElementId, _, cx| {
            this.examples.radio[i] = id.clone();
            cx.notify();
        }))
        .children(["photo", "video"].map(|k| treen::Radio::new(k).label(tr(k))));
    if i != 2 {
        return options.justify_center().into_any_element();
    }
    let hint = if preview.examples.radio[i] == "photo".into() {
        "image_hint"
    } else {
        "video_hint"
    };
    treen::form_field(tr("media_type"), options)
        .description(tr(hint))
        .into_any_element()
}
