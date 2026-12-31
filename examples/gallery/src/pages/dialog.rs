use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant("usage", render, |_| {
    r#"treen::open_dialog(window, cx, |dialog, _, _| {
    dialog.title("周报").child("3 个批次待审核。")
});"#
});

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"treen::Button::new("open").outline().label("打开对话框").on_click(|_, w, cx| {
    treen::open_dialog(w, cx, |d, _, _| {
        d.title("周报").child("3 个批次待审核。")
    });
})"#
    }),
    variant("examples.form", render, |_| {
        r#"let field = cx.new(|cx| InputState::new(window, cx));
treen::open_dialog(window, cx, move |dialog, _, _| {
    dialog.title("新建项目")
        .child(treen::form_field("项目名称", treen::Input::new(&field)))
        .footer(treen::form_buttons("project", "确定", false, |_, w, cx| {
            treen::close_dialog(w, cx);
        }))
});"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let field = preview.examples.dialog_field.clone();
    preview
        .trigger(if i == 0 { "open_dialog" } else { "new" })
        .when(i == 0, |b| b.outline())
        .on_click(move |_, w, cx| {
            let field = (i == 1).then(|| {
                field
                    .get_or_init(|| cx.new(|cx| treen::InputState::new(w, cx).placeholder(tr("enter"))))
                    .clone()
            });
            treen::open_dialog(w, cx, move |d, _, _| {
                d.title(tr(if i == 0 { "report" } else { "new" }))
                    .when(i == 0, |d| d.child(tr("report_detail")))
                    .when_some(field.as_ref(), |d, field| {
                        d.child(treen::form_field(tr("title"), treen::Input::new(field)))
                            .footer(treen::form_buttons("project", tr("confirm"), false, |_, w, cx| {
                                treen::close_dialog(w, cx);
                            }))
                    })
            });
        })
        .into_any_element()
}
