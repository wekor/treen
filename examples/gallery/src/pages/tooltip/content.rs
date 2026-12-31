//! Text, disabled triggers and lazily rendered content.

use treen::gpui::*;
use treen::{Button, IconName, Progress, Tooltip, Typography, h_flex, truncated, v_flex};

use super::{Variant, localized, variant};
use crate::tr;

pub(super) const BUTTONS: Variant = variant(
    "examples.tooltip_buttons",
    |_, _| {
        let info = Button::new("info")
            .outline()
            .icon(IconName::Info)
            .accessibility_label(tr("file_info"));
        h_flex()
            .gap_3()
            .child(Button::new("upload").label(tr("upload")).tooltip(tr("hints.upload")))
            .child(StatefulInteractiveElement::tooltip(info, |w, cx| {
                Tooltip::new(tr("file_info"))
                    .description(tr("hints.upload_types"))
                    .build(w, cx)
            }))
            .child(
                Button::new("share")
                    .outline()
                    .label(tr("share"))
                    .disabled(true)
                    .tooltip(tr("hints.share")),
            )
            .into_any_element()
    },
    |_| {
        localized(
            r#"use treen::{Button, IconName, Tooltip, h_flex, prelude::*};

let info = Button::new("info").outline().icon(IconName::Info)
    .accessibility_label("File info");
h_flex().gap_3()
    .child(Button::new("upload").label("Upload").tooltip("Choose files to upload"))
    .child(StatefulInteractiveElement::tooltip(info, |w, cx| {
        Tooltip::new("File info").description("PNG or JPEG, up to 10 MB.").build(w, cx)
    }))
    .child(Button::new("share").outline().label("Share").disabled(true)
        .tooltip("Upload a file before sharing it."))"#,
            r#"use treen::{Button, IconName, Tooltip, h_flex, prelude::*};

let info = Button::new("info").outline().icon(IconName::Info)
    .accessibility_label("文件信息");
h_flex().gap_3()
    .child(Button::new("upload").label("上传").tooltip("选择要上传的文件"))
    .child(StatefulInteractiveElement::tooltip(info, |w, cx| {
        Tooltip::new("文件信息").description("支持 PNG 或 JPEG，最大 10 MB。").build(w, cx)
    }))
    .child(Button::new("share").outline().label("分享").disabled(true)
        .tooltip("请先上传文件，再分享。"))"#,
        )
    },
);

pub(super) const WRAPPED: Variant = variant(
    "examples.tooltip_wrap",
    |p, _| truncated(p.id, tr("hints.access")).w(px(232.)).into_any_element(),
    |_| {
        localized(
            r#"use treen::{truncated, prelude::*};

let policy = concat!(
    "Anyone on your team can view and comment on this document. ",
    "Only editors can change the sharing settings.",
);
truncated("access", policy).w(px(232.))"#,
            r#"use treen::{truncated, prelude::*};

let policy = concat!(
    "团队成员都可以查看这份文档并发表评论。",
    "只有具备编辑权限的成员才能更改分享设置。",
);
truncated("access", policy).w(px(232.))"#,
        )
    },
);

pub(super) const LINK: Variant = variant(
    "examples.tooltip_link",
    |p, _| {
        treen::Link::new(p.id)
            .label(tr("gpui_docs"))
            .href("https://docs.rs/gpui")
            .preview_url(true)
            .into_any_element()
    },
    |_| {
        localized(
            r#"treen::Link::new("docs").label("Read the GPUI docs")
    .href("https://docs.rs/gpui")
    .preview_url(true)"#,
            r#"treen::Link::new("docs").label("阅读 GPUI 文档")
    .href("https://docs.rs/gpui")
    .preview_url(true)"#,
        )
    },
);

pub(super) const STORAGE: Variant = variant(
    "examples.tooltip_content",
    |p, _| {
        let button = p.trigger("storage_title").outline().icon(IconName::HardDrive);
        StatefulInteractiveElement::tooltip(button, |w, cx| {
            Tooltip::element(|_, _| {
                v_flex()
                    .w(px(208.))
                    .py_2()
                    .px_1()
                    .gap_2()
                    .child(tr("storage_used"))
                    .child(
                        Progress::new("quota")
                            .accessibility_label(tr("storage_title"))
                            .fraction(0.76),
                    )
                    .child(Typography::muted(tr("storage_left")))
            })
            .build(w, cx)
        })
        .into_any_element()
    },
    |_| {
        localized(
            r#"use treen::{Button, IconName, Progress, Tooltip, Typography, v_flex, prelude::*};

let button = Button::new("storage").outline()
    .icon(IconName::HardDrive).label("Workspace storage");
StatefulInteractiveElement::tooltip(button, |w, cx| {
    Tooltip::element(|_, _| {
        v_flex().w(px(208.)).py_2().px_1().gap_2()
            .child("38 GB of 50 GB used")
            .child(Progress::new("quota").accessibility_label("Workspace storage")
                .fraction(0.76))
            .child(Typography::muted("12 GB left for new files."))
    }).build(w, cx)
})"#,
            r#"use treen::{Button, IconName, Progress, Tooltip, Typography, v_flex, prelude::*};

let button = Button::new("storage").outline()
    .icon(IconName::HardDrive).label("工作区存储空间");
StatefulInteractiveElement::tooltip(button, |w, cx| {
    Tooltip::element(|_, _| {
        v_flex().w(px(208.)).py_2().px_1().gap_2()
            .child("已使用 38 GB，共 50 GB")
            .child(Progress::new("quota").accessibility_label("工作区存储空间")
                .fraction(0.76))
            .child(Typography::muted("还可上传 12 GB 的文件。"))
    }).build(w, cx)
})"#,
        )
    },
);

pub(super) const POSITIONS: Variant = variant(
    "examples.positions",
    |_, _| {
        h_flex()
            .py_8()
            .gap_3()
            .children(
                [
                    ("hints.left", Anchor::LeftCenter),
                    ("hints.above", Anchor::TopCenter),
                    ("hints.below", Anchor::BottomCenter),
                    ("hints.right", Anchor::RightCenter),
                ]
                .map(|(id, anchor)| {
                    let label = tr(id);
                    Button::new(id)
                        .outline()
                        .label(label.clone())
                        .tooltip(label)
                        .tooltip_placement(anchor)
                }),
            )
            .into_any_element()
    },
    |_| {
        localized(
            r#"use treen::{Button, gpui::*, h_flex};

let positions = [
    ("Left", Anchor::LeftCenter), ("Above", Anchor::TopCenter),
    ("Below", Anchor::BottomCenter), ("Right", Anchor::RightCenter),
];
h_flex().gap_3().children(positions.map(|(label, anchor)| {
    Button::new(label).outline().label(label)
        .tooltip(label).tooltip_placement(anchor)
}))"#,
            r#"use treen::{Button, gpui::*, h_flex};

let positions = [
    ("左侧", Anchor::LeftCenter), ("上方", Anchor::TopCenter),
    ("下方", Anchor::BottomCenter), ("右侧", Anchor::RightCenter),
];
h_flex().gap_3().children(positions.map(|(label, anchor)| {
    Button::new(label).outline().label(label)
        .tooltip(label).tooltip_placement(anchor)
}))"#,
        )
    },
);
