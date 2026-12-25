use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::{ButtonVariant, ButtonVariants as _};

use super::{Preview, Variant, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant("usage", render, |_| {
    r#"use treen::open_alert_dialog;

open_alert_dialog(window, cx, |dialog, _, _| {
    dialog.title("归档此项目？").show_cancel(true).ok_text("确定")
});"#
});

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.confirmation", render, |_| {
        r#"use treen::{Button, ButtonVariant};

Button::new("archive").label("确定").on_click(|_, window, cx| {
    treen::open_alert_dialog(window, cx, |dialog, _, _| {
        dialog.title("归档此项目？")
            .description("归档后可以随时恢复。")
            .show_cancel(true)
            .ok_text("确定")
            .ok_variant(ButtonVariant::Primary)
    });
})"#
    }),
    variant("examples.destructive", render, |_| {
        r#"use treen::{Button, ButtonVariant, ButtonVariants as _};

Button::new("delete").destructive().label("删除").on_click(|_, window, cx| {
    treen::open_alert_dialog(window, cx, |dialog, _, _| {
        dialog.title("删除这份草稿？")
            .description("草稿删除后将无法恢复。")
            .show_cancel(true)
            .ok_text("删除")
            .ok_variant(ButtonVariant::Destructive)
    });
})"#
    }),
    variant("examples.small", render, |_| {
        r#"treen::open_alert_dialog(window, cx, |dialog, _, _| {
    dialog.small().title("归档此项目？").description("归档后可以随时恢复。").show_cancel(true)
});"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    preview
        .trigger(if i != 1 { "confirm" } else { "remove" })
        .when(i == 1, |b| b.destructive())
        .on_click(move |_, w, cx| {
            treen::open_alert_dialog(w, cx, move |d, _, _| {
                d.when(i == 2, |d| d.small())
                    .title(tr(if i != 1 { "archive" } else { "delete" }))
                    .show_cancel(true)
                    .description(tr(if i != 1 { "archive_detail" } else { "delete_detail" }))
                    .ok_text(tr(if i != 1 { "confirm" } else { "remove" }))
                    .ok_variant(if i != 1 {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Destructive
                    })
                    .on_ok(|_, w, cx| {
                        note(tr("done"), w, cx);
                        true
                    })
            });
        })
        .into_any_element()
}
