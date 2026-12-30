pub mod example;

use treen::gpui::*;

use super::{Preview, Variant, standalone, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        let field = p
            .examples
            .usage_form
            .get_or_init(|| cx.new(|cx| treen::InputState::new(p.window, cx)));
        treen::form_field(tr("title"), treen::Input::new(field))
            .w_full()
            .max_w(px(320.))
            .into_any_element()
    },
    |_| {
        r#"use treen::{Input, InputState, form_field, gpui::{Styled, px}};

let field = window.use_keyed_state("name", cx, InputState::new);
form_field("项目名称", Input::new(&field))
    .w_full()
    .max_w(px(320.))"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    standalone(
        "examples.complete_form",
        |p, cx| {
            if p.compact {
                render(p, cx)
            } else {
                super::demo(&p.examples.form_example, example::ProjectForm::new)
            }
        },
        |_| include_str!("example.rs"),
    ),
    variant("examples.field", render, |_| {
        r#"let field = window.use_keyed_state("name", cx, treen::InputState::new);
treen::form_field("项目名称", treen::Input::new(&field))"#
    }),
    variant("examples.validation", render, |_| {
        r#"let field = window.use_keyed_state("name", cx, treen::InputState::new);
let invalid = field.read(cx).value().trim().is_empty();
treen::form_field("项目名称", treen::Input::new(&field))
    .error(invalid.then(|| "请填写名称".into()))"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index.saturating_sub(1);
    let field = preview.examples.fields[i].get_or_init(|| {
        let field = cx.new(|cx| treen::InputState::new(preview.window, cx).placeholder(tr("enter")));
        if i == 1 {
            treen::redraw_on_change(&field, cx);
        }
        field
    });
    let invalid = i == 1 && field.read(cx).value().trim().is_empty();
    treen::form_field(tr("title"), treen::Input::new(field))
        .error(invalid.then(|| tr("required")))
        .w_full()
        .max_w(px(320.))
        .into_any_element()
}
