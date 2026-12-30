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
            .usage_input
            .get_or_init(|| cx.new(|cx| InputState::new(p.window, cx)));
        treen::Input::new(field).into_any_element()
    },
    |_| {
        r#"use treen::{Input, InputState};

let field = window.use_keyed_state("field", cx, InputState::new);
Input::new(&field)"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"let field = window.use_keyed_state("name", cx, |window, cx| {
    InputState::new(window, cx).placeholder("请输入项目名称")
});
Input::new(&field)"#
    }),
    variant("examples.search", render, |_| {
        r#"let field = window.use_keyed_state("field", cx, InputState::new);
treen::search_input(&field, cx)"#
    }),
    variant("examples.clearable", render, |_| {
        r#"let field = window.use_keyed_state("field", cx, InputState::new);
Input::new(&field).cleanable(true)"#
    }),
    variant("examples.disabled", render, |_| {
        r#"let field = window.use_keyed_state("field", cx, InputState::new);
Input::new(&field).disabled(true)"#
    }),
    variant("examples.password", render, |_| {
        r#"let password = window.use_keyed_state("password", cx, |window, cx| InputState::new(window, cx).masked(true));
Input::new(&password).mask_toggle()"#
    }),
    variant("examples.read_only", render, |_| {
        r#"let path = window.use_keyed_state("path", cx, |window, cx| InputState::new(window, cx).default_value("workspace/reports"));
Input::new(&path).read_only(true)"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let field = preview.examples.inputs[i].get_or_init(|| {
        cx.new(|cx| {
            let hint = match i {
                1 => "search_label",
                4 => "password",
                _ => "enter",
            };
            let field = InputState::new(preview.window, cx).placeholder(tr(hint)).masked(i == 4);
            if i == 2 {
                field.default_value(tr("title_sample"))
            } else if i == 5 {
                field.default_value("workspace/reports")
            } else {
                field
            }
        })
    });
    if i == 1 {
        treen::search_input(field, cx)
    } else {
        treen::Input::new(field)
            .cleanable(i == 2)
            .disabled(i == 3)
            .read_only(i == 5)
            .when(i == 4, |field| field.mask_toggle())
    }
    .into_any_element()
}
