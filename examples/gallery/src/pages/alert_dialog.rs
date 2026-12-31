use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::{ButtonVariant, ButtonVariants as _};

use super::{Preview, Variant, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant("usage", render, |_| {
    r#"use treen::open_alert_dialog;

open_alert_dialog(window, cx, |dialog, _, _| {
    dialog.title("归档此项目？").show_cancel(true).ok_text("归档项目")
});"#
});

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.confirmation", render, |_| {
        r#"treen::Button::new("confirm").outline().label("打开确认框")
    .on_click(|_, window, cx| {
        treen::open_alert_dialog(window, cx, |dialog, _, _| {
            dialog.title("归档此项目？")
                .description("归档后可以随时恢复。")
                .show_cancel(true)
                .ok_text("归档项目")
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
    variant(
        "examples.project_archive",
        |p, cx| {
            treen::h_flex()
                .w_full()
                .max_w(px(336.))
                .justify_between()
                .child(
                    treen::v_flex()
                        .gap_1()
                        .child(text!(tr("coastal_atlas")))
                        .child(treen::Typography::muted(tr("archive_detail"))),
                )
                .child(render(p, cx))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Button, ButtonVariant, Typography, h_flex, prelude::*, v_flex};

let archive = Button::new("archive").label("归档项目").on_click(|_, window, cx| {
    treen::open_alert_dialog(window, cx, |dialog, _, _| {
        dialog.title("归档此项目？")
            .description("归档后可以随时恢复。")
            .show_cancel(true)
            .ok_text("归档项目")
            .ok_variant(ButtonVariant::Primary)
    });
});

h_flex().w_full().max_w(px(336.)).justify_between()
    .child(v_flex().gap_1()
        .child(text!("海岸图鉴"))
        .child(Typography::muted("归档后可以随时恢复。")))
    .child(archive)"#
        },
    ),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    preview
        .trigger(match i {
            0 => "open_alert",
            1 => "remove",
            _ => "archive_action",
        })
        .when(i == 0, |b| b.outline())
        .when(i == 1, |b| b.destructive())
        .on_click(move |_, w, cx| {
            treen::open_alert_dialog(w, cx, move |d, _, _| {
                d.when(i == 2, |d| d.small())
                    .title(tr(if i != 1 { "archive" } else { "delete" }))
                    .show_cancel(true)
                    .description(tr(if i != 1 { "archive_detail" } else { "delete_detail" }))
                    .ok_text(tr(if i != 1 { "archive_action" } else { "remove" }))
                    .ok_variant(if i != 1 {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Destructive
                    })
                    .on_ok(move |_, w, cx| {
                        note(tr(if i == 1 { "draft_deleted" } else { "archived" }), w, cx);
                        true
                    })
            });
        })
        .into_any_element()
}
