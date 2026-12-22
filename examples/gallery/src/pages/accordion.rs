use treen::gpui::*;
use treen::theme::{ActiveTheme as _, ColorName};
use treen::{Accordion, AccordionItem, IconName, LayoutDirection, Sizable as _, Size};

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        Accordion::new("sections")
            .items(["sync", "files"].map(|key| {
                AccordionItem::new(key, tr(key))
                    .open(p.examples.usage_section.as_deref() == Some(key))
                    .child(tr(if key == "sync" { "sync_detail" } else { "files_detail" }))
            }))
            .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
                this.examples.usage_section = keys.first().cloned();
                cx.notify();
            }))
            .into_any_element()
    },
    |_| {
        r#"treen::Accordion::new("sections")
    .items(["Sync", "Files"].map(|key| {
        treen::AccordionItem::new(key, key)
            .open(self.section.as_deref() == Some(key))
            .child("Details")
    }))
    .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
        this.section = keys.first().cloned();
        cx.notify();
    }))"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.single_section", render, |_| {
        r#"treen::Accordion::new("settings")
    .items(["sync", "access", "files"].map(|key| {
        treen::AccordionItem::new(key, key)
            .open(self.open.as_deref() == Some(key))
            .child("Details")
    }))
    .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
        this.open = keys.first().cloned();
        cx.notify();
    }))"#
    }),
    variant("examples.multiple_sections", render, |_| {
        r#"treen::Accordion::new("settings").multiple(true)
    .items(["sync", "access", "files"].map(|key| {
        treen::AccordionItem::new(key, key)
            .open(self.open.contains(&key.into()))
            .disabled(key == "files")
            .child("Details")
    }))
    .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
        this.open = keys.to_vec();
        cx.notify();
    }))"#
    }),
    variant(
        "examples.required_section",
        |p, cx| {
            group(&p, cx)
                .bordered(true)
                .collapsible(false)
                .keep_mounted(true)
                .items(
                    [
                        ("sync", "sync_detail", IconName::Settings),
                        ("access", "access_detail", IconName::Lock),
                    ]
                    .map(|(key, detail, icon)| {
                        item(&p, key, tr(key))
                            .icon(icon)
                            .title(div().text_sm().child(tr(key)))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(tr(detail)),
                            )
                    }),
                )
                .into_any_element()
        },
        |_| {
            r#"treen::Accordion::new("settings")
    .bordered(true).collapsible(false).keep_mounted(true)
    .items([("sync", treen::IconName::Settings), ("access", treen::IconName::Lock)]
        .map(|(key, icon)| treen::AccordionItem::new(key, key)
            .title(div().text_sm().child(key)).icon(icon)
            .open(self.section.as_deref() == Some(key)).child("Details")))
    .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
        this.section = keys.first().cloned();
        cx.notify();
    }))"#
        },
    ),
    variant(
        "examples.sizes",
        |p, cx| {
            group(&p, cx)
                .small()
                .items([
                    item(&p, "access", tr("examples.xsmall"))
                        .xsmall()
                        .child(tr("access_detail")),
                    item(&p, "sync", tr("examples.small")).child(tr("sync_detail")),
                    item(&p, "files", tr("examples.medium"))
                        .with_size(Size::Medium)
                        .child(tr("files_detail")),
                    item(&p, "report", tr("examples.large"))
                        .large()
                        .child(tr("report_detail")),
                ])
                .into_any_element()
        },
        |_| {
            r#"use treen::{Accordion, AccordionItem, Sizable, Size};
let item = |key: &'static str| AccordionItem::new(key, key)
    .open(self.section.as_deref() == Some(key)).child("Details");
Accordion::new("sizes").small()
    .items([item("Extra small").xsmall(), item("Small"),
        item("Medium").with_size(Size::Medium), item("Large").large()])
    .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
        this.section = keys.first().cloned();
        cx.notify();
    }))"#
        },
    ),
    variant(
        "examples.section_styles",
        |p, cx| {
            let t = cx.theme();
            let accent = t.tint_foreground(ColorName::Blue);
            group(&p, cx)
                .item(
                    item(&p, "sync", tr("sync"))
                        .rounded_lg()
                        .bg(t.tint_background(ColorName::Blue))
                        .px_1()
                        .title_style(|s| s.text_color(accent).font_weight(FontWeight::SEMIBOLD))
                        .hover(|s| s.bg(accent.opacity(0.12)))
                        .content_style(|s| s.pb_3().text_sm().text_color(t.muted_foreground))
                        .child(tr("sync_detail")),
                )
                .item(item(&p, "files", tr("files")).child(tr("files_detail")))
                .into_any_element()
        },
        |_| {
            r#"use treen::theme::{ActiveTheme as _, ColorName};
let t = cx.theme();
let accent = t.tint_foreground(ColorName::Blue);
treen::Accordion::new("custom")
    .item(treen::AccordionItem::new("sync", "Sync")
        .open(self.section.as_deref() == Some("sync"))
        .rounded_lg().bg(t.tint_background(ColorName::Blue)).px_1()
        .title_style(|s| s.text_color(accent).font_weight(FontWeight::SEMIBOLD))
        .hover(|s| s.bg(accent.opacity(0.12)))
        .content_style(|s| s.pb_3().text_sm().text_color(t.muted_foreground))
        .child("Sync changes every hour."))
    .item(treen::AccordionItem::new("files", "Files")
        .open(self.section.as_deref() == Some("files")).child("Stored locally"))
    .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
        this.section = keys.first().cloned();
        cx.notify();
    }))"#
        },
    ),
    variant(
        "examples.rtl",
        |p, cx| {
            group(&p, cx)
                .direction(LayoutDirection::Rtl)
                .bordered(true)
                .item(
                    item(&p, "sync", "المزامنة")
                        .icon(IconName::Settings)
                        .child("تتم مزامنة التغييرات كل ساعة."),
                )
                .item(
                    item(&p, "access", "صلاحيات الوصول")
                        .icon(IconName::Lock)
                        .child("لأعضاء الفريق فقط."),
                )
                .into_any_element()
        },
        |_| {
            r#"use treen::{Accordion, AccordionItem, IconName, LayoutDirection};
Accordion::new("rtl").direction(LayoutDirection::Rtl).bordered(true)
    .item(AccordionItem::new("sync", "المزامنة").icon(IconName::Settings)
        .open(self.section.as_deref() == Some("sync"))
        .child("تتم مزامنة التغييرات كل ساعة."))
    .item(AccordionItem::new("access", "صلاحيات الوصول").icon(IconName::Lock)
        .open(self.section.as_deref() == Some("access"))
        .child("لأعضاء الفريق فقط."))
    .on_change(cx.listener(|this, keys: &[SharedString], _, cx| {
        this.section = keys.first().cloned();
        cx.notify();
    }))"#
        },
    ),
];

fn group(p: &Preview, cx: &Context<Gallery>) -> Accordion {
    let i = p.index;
    Accordion::new(p.id).on_change(cx.listener(move |this, keys: &[SharedString], _, cx| {
        this.examples.sections[i] = keys.to_vec();
        cx.notify();
    }))
}

fn item(p: &Preview, key: &'static str, label: impl Into<SharedString>) -> AccordionItem {
    let open = !p.compact && p.examples.sections[p.index].iter().any(|k| k.as_ref() == key);
    AccordionItem::new(key, label).open(open)
}

fn render(p: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = p.index;
    let items = [
        ("sync", "sync_detail"),
        ("access", "access_detail"),
        ("files", "files_detail"),
    ];
    let count = if p.compact { 2 } else { items.len() };
    group(&p, cx)
        .multiple(i == 1)
        .items(items.into_iter().take(count).map(|(key, detail)| {
            item(&p, key, tr(key)).disabled(i == 1 && key == "files").child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(detail)),
            )
        }))
        .into_any_element()
}
