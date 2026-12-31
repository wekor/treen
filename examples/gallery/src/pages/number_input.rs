use treen::InputState;
use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        let field = p
            .examples
            .usage_number
            .get_or_init(|| cx.new(|cx| InputState::new(p.window, cx).placeholder(tr("enter_quantity"))));
        treen::NumberInput::new(field)
            .accessibility_label(tr("quantity"))
            .into_any_element()
    },
    |_| {
        r#"use treen::{InputState, NumberInput};

let field = window.use_keyed_state("quantity", cx, |window, cx| {
    InputState::new(window, cx).placeholder("请输入数量")
});
NumberInput::new(&field).accessibility_label("数量")"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"let field = window.use_keyed_state("count", cx, |window, cx| {
    InputState::new(window, cx).placeholder("请输入数量")
});
NumberInput::new(&field).accessibility_label("数量")"#
    }),
    variant("examples.decimal_0_1", render, |_| {
        r#"let field = cx.new(|cx| {
    InputState::new(window, cx).default_value("1.5").step(0.1).min(0.)
});
NumberInput::new(&field).unit("MB")"#
    }),
    variant("examples.range_0_10", render, |_| {
        r#"let field = cx.new(|cx| {
    InputState::new(window, cx).default_value("10").min(0.).max(10.)
});
let _value: Option<f64> = field.read(cx).numeric_value();
NumberInput::new(&field)"#
    }),
    variant("examples.disabled", render, |_| {
        r#"let field = cx.new(|cx| {
    InputState::new(window, cx).default_value("3")
});
NumberInput::new(&field).disabled(true)"#
    }),
    variant("examples.with_description", render, |_| {
        r#"use treen::{InputState, NumberInput, form_field, gpui::Styled};

let field = window.use_keyed_state("retention", cx, |window, cx| {
    InputState::new(window, cx).default_value("3").min(1.).max(30.)
});
form_field("备份保留时间", NumberInput::new(&field).unit("天"))
    .w_full()
    .description("可设置为 1 至 30 天，到期自动删除。")"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let field = preview.examples.numbers[i].get_or_init(|| {
        cx.new(|cx| {
            let state = InputState::new(preview.window, cx);
            match i {
                0 => state.placeholder(tr("enter_quantity")),
                4 => state.default_value("3").min(1.).max(30.),
                1 => state.default_value("1.5").step(0.1).min(0.),
                2 => state.default_value("10").min(0.).max(10.),
                _ => state.default_value("3"),
            }
        })
    });
    if i == 4 {
        return treen::form_field(tr("backup_days"), treen::NumberInput::new(field).unit(tr("days_unit")))
            .w_full()
            .description(tr("backup_hint"))
            .into_any_element();
    }
    treen::NumberInput::new(field)
        .accessibility_label(tr(if i == 1 { "size" } else { "quantity" }))
        .when(i == 1, |field| field.unit("MB"))
        .disabled(i == 3)
        .into_any_element()
}
