use treen::TextareaState;
use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, _| treen::Textarea::new(&p.examples.usage_area).into_any_element(),
    |_| {
        r#"use treen::{Textarea, TextareaState};

let field = cx.new(|cx| TextareaState::new(window, cx).rows(3));
Textarea::new(&field)"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"let field = cx.new(|cx| {
    TextareaState::new(window, cx).rows(3).placeholder("请输入备注")
});
Textarea::new(&field)"#
    }),
    variant("examples.with_value", render, |_| {
        r#"let field = cx.new(|cx| {
    TextareaState::new(window, cx).rows(3).default_value("周报\n3 个批次待审核。")
});
Textarea::new(&field)"#
    }),
    variant("examples.invalid", render, |_| {
        r#"let field = cx.new(|cx| {
    TextareaState::new(window, cx).rows(3).placeholder("请输入备注")
});
Textarea::new(&field).invalid(true)"#
    }),
    variant("examples.disabled", render, |_| {
        r#"let field = cx.new(|cx| {
    TextareaState::new(window, cx).rows(3).placeholder("请输入备注")
});
Textarea::new(&field).disabled(true)"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::Textarea::new(&preview.examples.areas[i])
        .invalid(i == 2)
        .disabled(i == 3)
        .into_any_element()
}

pub(super) fn fields(window: &mut Window, cx: &mut Context<Gallery>) -> [Entity<TextareaState>; 4] {
    std::array::from_fn(|i| {
        cx.new(|cx| {
            let field = TextareaState::new(window, cx).rows(3).placeholder(tr("notes"));
            if i == 1 {
                field.default_value(format!("{}\n{}", tr("report"), tr("report_detail")))
            } else {
                field
            }
        })
    })
}
