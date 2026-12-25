use treen::gpui::*;
use treen::theme::ActiveTheme as _;
use treen::{LayoutDirection, Sizable as _};

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        treen::Collapsible::new("more", tr("details"))
            .open(p.examples.usage_open)
            .on_open_change(cx.listener(|this, &open, _, cx| {
                this.examples.usage_open = open;
                cx.notify();
            }))
            .child(div().px(cx.theme().space().s8).child(tr("report_detail")))
            .into_any_element()
    },
    |_| {
        r#"treen::Collapsible::new("more", "Details")
    .open(self.open)
    .on_open_change(cx.listener(|this, &open, _, cx| {
        this.open = open;
        cx.notify();
    }))
    .child("Build completed")"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.basic", render, |_| {
        r#"treen::Collapsible::new("report", "Weekly report")
    .open(self.open)
    .on_open_change(cx.listener(|this, &open, _, cx| {
        this.open = open;
        cx.notify();
    }))
    .child("Three batches are ready for review.")"#
    }),
    variant(
        "examples.disabled",
        |_, _| {
            treen::Collapsible::new("locked", tr("details"))
                .disabled(true)
                .child(tr("report_detail"))
                .into_any_element()
        },
        |_| {
            r#"treen::Collapsible::new("locked", "Details")
    .disabled(true).child("Build completed")"#
        },
    ),
    variant(
        "examples.custom_trigger",
        |p, cx| {
            let open = p.examples.custom_open;
            let arrow = if open {
                treen::IconName::ChevronDown
            } else {
                treen::IconName::ChevronRight
            };
            treen::Collapsible::new(p.id, tr("report"))
                .open(open)
                .keep_mounted(true)
                .trigger(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .px_2()
                        .text_sm()
                        .child(treen::Icon::new(arrow))
                        .child(tr("report")),
                )
                .on_open_change(cx.listener(|this, &open, _, cx| {
                    this.examples.custom_open = open;
                    cx.notify();
                }))
                .child(
                    div()
                        .text_sm()
                        .pl_8()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr("report_detail")),
                )
                .into_any_element()
        },
        |_| {
            r#"let arrow = if self.open {
    treen::IconName::ChevronDown
} else {
    treen::IconName::ChevronRight
};
treen::Collapsible::new("report", "Weekly report")
    .open(self.open).keep_mounted(true)
    .trigger(div().flex().gap_2().items_center()
        .child(treen::Icon::new(arrow)).child("Weekly report"))
    .on_open_change(cx.listener(|this, &open, _, cx| {
        this.open = open;
        cx.notify();
    }))
    .child("Three batches are ready for review.")"#
        },
    ),
    variant(
        "examples.rtl",
        |p, cx| {
            treen::Collapsible::new(p.id, "التفاصيل")
                .small()
                .direction(LayoutDirection::Rtl)
                .icon(treen::IconName::Settings)
                .open(p.examples.rtl_open)
                .on_open_change(cx.listener(|this, &open, _, cx| {
                    this.examples.rtl_open = open;
                    cx.notify();
                }))
                .child("تتم مزامنة التغييرات كل ساعة.")
                .into_any_element()
        },
        |_| {
            r#"use treen::{Collapsible, IconName, LayoutDirection, Sizable};
Collapsible::new("more", "التفاصيل")
    .small().direction(LayoutDirection::Rtl).icon(IconName::Settings)
    .open(self.open)
    .on_open_change(cx.listener(|this, &open, _, cx| {
        this.open = open;
        cx.notify();
    }))
    .child("تتم مزامنة التغييرات كل ساعة.")"#
        },
    ),
];

fn render(p: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    treen::Collapsible::new(p.id, tr("report"))
        .open(p.examples.details_open)
        .on_open_change(cx.listener(|this, &open, _, cx| {
            this.examples.details_open = open;
            cx.notify();
        }))
        .child(
            div()
                .px(cx.theme().space().s8)
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(tr("report_detail")),
        )
        .into_any_element()
}
