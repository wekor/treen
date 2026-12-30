pub mod example;

use treen::gpui::*;

use super::{Preview, Variant, standalone, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        let field = p.examples.usage_select.get_or_init(|| {
            cx.new(|cx| {
                treen::SelectState::with_value(vec![treen::SelectItem::new("photo", tr("photo"))], Some("photo"), cx)
            })
        });
        treen::Select::new(field).into_any_element()
    },
    |_| {
        r#"use treen::{Select, SelectItem, SelectState};

let items = vec![SelectItem::new("photo", "照片")];
let state = window.use_keyed_state("photo", cx, |_, cx| SelectState::with_value(items, Some("photo"), cx));
Select::new(&state)"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    standalone(
        "examples.complete_select",
        |p, cx| {
            if p.compact {
                render(p, cx)
            } else {
                super::demo(&p.examples.select_example, example::Teams::new)
            }
        },
        |_| include_str!("example.rs"),
    ),
    variant("examples.default", render, |_| {
        r#"let items = vec![
    SelectItem::new("photo", "照片"),
    SelectItem::new("video", "视频"),
    SelectItem::new("audio", "音频"),
];
let field = window.use_keyed_state("media", cx, |_, cx| {
    SelectState::with_value(items, Some("photo"), cx)
});
Select::new(&field)"#
    }),
    variant("examples.disabled", render, |_| {
        r#"let items = vec![
    SelectItem::new("photo", "照片"),
    SelectItem::new("video", "视频"),
    SelectItem::new("audio", "音频"),
];
let field = window.use_keyed_state("media", cx, |_, cx| {
    SelectState::with_value(items, Some("photo"), cx)
});
Select::new(&field).disabled(true)"#
    }),
    variant("examples.searchable", render, |_| {
        r#"let items = vec![
    SelectItem::new("photo", "照片"),
    SelectItem::new("video", "视频"),
    SelectItem::new("audio", "音频"),
];
let field = window.use_keyed_state("media", cx, |_, cx| {
    SelectState::with_value(items, Some("photo"), cx)
        .searchable(true)
});
Select::new(&field)"#
    }),
    variant("examples.multiple", render, |_| {
        r#"let items = vec![
    SelectItem::new("photo", "照片"),
    SelectItem::new("video", "视频"),
    SelectItem::new("audio", "音频"),
];
let field = window.use_keyed_state("media", cx, |_, cx| {
    SelectState::with_values(items, &["photo", "audio"], cx)
});
Select::new(&field)"#
    }),
    variant("examples.searchable_multiple", render, |_| {
        r#"let items = vec![
    SelectItem::new("photo", "照片"),
    SelectItem::new("video", "视频"),
    SelectItem::new("audio", "音频"),
];
let field = window.use_keyed_state("media", cx, |_, cx| {
    SelectState::with_values(items, &["photo", "audio"], cx)
        .searchable(true)
});
Select::new(&field)"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index.saturating_sub(1);
    let field = preview.examples.select[i].get_or_init(|| {
        cx.new(|cx| {
            let items = ["photo", "video", "audio"]
                .map(|key| treen::SelectItem::new(key, tr(key)))
                .to_vec();
            let state = if i >= 3 {
                treen::SelectState::with_values(items, &["photo", "audio"], cx)
            } else {
                treen::SelectState::with_value(items, Some("photo"), cx)
            };
            state.searchable(i == 2 || i == 4)
        })
    });
    treen::Select::new(field)
        .accessibility_label(tr("files"))
        .disabled(i == 1)
        .into_any_element()
}
