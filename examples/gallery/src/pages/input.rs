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
    InputState::new(window, cx).placeholder("项目名称")
});
Input::new(&field).accessibility_label("项目名称")"#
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
    variant("examples.with_description", render, |_| {
        r#"use treen::{Input, InputState, form_field, gpui::Styled};

let field = window.use_keyed_state("name", cx, |window, cx| {
    InputState::new(window, cx).placeholder("例如，海岸图鉴")
});
form_field("项目名称", Input::new(&field))
    .w_full()
    .description("团队成员可以用这个名称搜索项目。")"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let field = preview.examples.inputs[i].get_or_init(|| {
        cx.new(|cx| {
            let hint = match i {
                0 => "title",
                6 => "project_example",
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
    if i == 6 {
        return treen::form_field(tr("title"), treen::Input::new(field))
            .w_full()
            .description(tr("project_hint"))
            .into_any_element();
    }
    if i == 1 {
        treen::search_input(field, cx)
    } else {
        treen::Input::new(field)
            .when(i == 0, |field| field.accessibility_label(tr("title")))
            .cleanable(i == 2)
            .disabled(i == 3)
            .read_only(i == 5)
            .when(i == 4, |field| field.mask_toggle())
    }
    .into_any_element()
}
