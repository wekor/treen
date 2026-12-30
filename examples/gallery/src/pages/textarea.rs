use treen::TextareaState;
use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        let field = p
            .examples
            .usage_area
            .get_or_init(|| cx.new(|cx| TextareaState::new(p.window, cx)));
        treen::Textarea::new(field).into_any_element()
    },
    |_| {
        r#"use treen::{Textarea, TextareaState};

let field = cx.new(|cx| TextareaState::new(window, cx));
Textarea::new(&field)"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"let field = cx.new(|cx| {
    TextareaState::new(window, cx).placeholder("请输入备注")
});
Textarea::new(&field)"#
    }),
    variant("examples.with_value", render, |_| {
        r#"let field = cx.new(|cx| {
    TextareaState::new(window, cx).default_value("周报\n3 个批次待审核。")
});
Textarea::new(&field)"#
    }),
    variant("examples.invalid", render, |_| {
        r#"let field = cx.new(|cx| {
    TextareaState::new(window, cx).placeholder("请输入备注")
});
Textarea::new(&field).invalid(true)"#
    }),
    variant("examples.disabled", render, |_| {
        r#"let field = cx.new(|cx| {
    TextareaState::new(window, cx).placeholder("请输入备注")
});
Textarea::new(&field).disabled(true)"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let field = preview.examples.areas[i].get_or_init(|| {
        cx.new(|cx| {
            let field = TextareaState::new(preview.window, cx).placeholder(tr("notes"));
            if i == 1 {
                field.default_value(format!("{}\n{}", tr("report"), tr("report_detail")))
            } else {
                field
            }
        })
    });
    treen::Textarea::new(field)
        .invalid(i == 2)
        .disabled(i == 3)
        .into_any_element()
}
