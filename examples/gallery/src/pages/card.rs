use treen::gpui::*;
use treen::table::{Table, TableBody, TableCell, row};
use treen::theme::ActiveTheme as _;
use treen::{
    Badge, Button, Card, Icon, IconName, LayoutDirection, ScrollableElement as _, Sizable as _, h_flex, soft_shadow,
};

use super::{Preview, Variant, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!("usage", treen::Card::new().title("Studio"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.basic", render, |_| {
        r#"Card::new().w_full().max_w(px(320.))
    .title("周报")
    .description("3 个批次待审核。")"#
    }),
    variant("examples.small", render, |_| {
        r#"use treen::{Card, gpui::ParentElement};

Card::new().small()
    .title("周报")
    .child("3 个批次待审核。")"#
    }),
    variant("examples.spacing", render, |_| {
        r#"use treen::{Card, gpui::{ParentElement, px}};

Card::new().spacing(px(24.))
    .title("周报")
    .child("3 个批次待审核。")"#
    }),
    variant("examples.with_action", render, |_| {
        r#"use treen::{Button, Card, Notification, Sizable, push_notification};

Card::new()
    .title("周报")
    .description("3 个批次待审核。")
    .footer(Button::new("view").small().label("查看详情")
        .on_click(|_, window, cx| {
            push_notification(window, Notification::success("详情"), cx);
        }))"#
    }),
    variant("examples.clickable", render, |_| {
        r#"use treen::{Button, Card, Notification, Sizable, gpui::ParentElement, h_flex, push_notification};

Card::new().id("report")
    .title("周报")
    .description("3 个批次待审核。")
    .action(Button::copy("copy", "周报"))
    .child(h_flex().child(Button::new("save").small().label("保存")
        .on_click(|_, window, cx| {
            push_notification(window, Notification::success("更改已保存"), cx);
        })))
    .on_click(|_, window, cx| {
        push_notification(window, Notification::success("详情"), cx);
    })"#
    }),
    variant("examples.with_status", render, |_| {
        r#"use treen::{Badge, Card, Icon, IconName, h_flex, prelude::*};

Card::new()
    .title_slot(h_flex().gap_2()
        .child(text!("周报"))
        .child(Badge::secondary().label("待处理")))
    .description_slot(h_flex().gap_1()
        .child(Icon::new(IconName::FileText).small())
        .child(text!("3 个批次待审核。")))"#
    }),
    variant("examples.cover_image", render, |_| {
        r#"use treen::{Card, gpui::{ObjectFit, Styled, StyledImage, img, px}, soft_shadow};

Card::new()
    .shadow(soft_shadow(cx))
    .cover(img("dawn.png").h(px(120.)).object_fit(ObjectFit::Cover))
    .title("周报")
    .description("3 个批次待审核。")"#
    }),
    example!(
        "examples.rtl",
        Card::new()
            .w_full()
            .max_w(px(320.))
            .direction(LayoutDirection::Rtl)
            .title("التقرير الأسبوعي")
            .description("ثلاث دفعات جاهزة للمراجعة.")
            .action(Button::copy("copy-title", "التقرير الأسبوعي"))
            .footer(
                Button::new("view")
                    .small()
                    .label("عرض التفاصيل")
                    .on_click(|_, window, cx| {
                        treen::push_notification(window, treen::Notification::success("ثلاث دفعات جاهزة للمراجعة."), cx);
                    })
            )
    ),
    variant("examples.with_progress", render, |_| {
        r#"use treen::{Card, Progress, Typography, prelude::*};

Card::new().w_full().max_w(px(320.))
    .title("工作区存储空间")
    .description("已使用 38 GB，共 50 GB")
    .child(Progress::new("storage").accessibility_label("工作区存储空间").fraction(0.76))
    .footer(Typography::muted("还可上传 12 GB 的文件。"))"#
    }),
    variant("examples.section_styles", sections, |_| {
        r#"use treen::{Card, prelude::*, table::{Table, TableBody, TableCell, row}};

let row_height = cx.theme().metrics().table_row_height;
let files = Table::new().child(TableBody::new().children((1..=12).map(|i| {
    row().h(row_height)
        .child(TableCell::new().pl_4().child(format!("report-{i:02}.csv")))
        .child(TableCell::new().pr_4().text_right().child(format!("{i} MB")))
})));
let height = row_height * 2.;
Card::new().w_full().max_w(px(320.)).gap_0()
    .title("文件")
    .header_style(|s| s.border_b_1())
    .content_style(|s| s.px_0())
    .child(div().h(height).child(files).overflow_y_scrollbar())
    .footer("文件存储在本机。")
    .footer_style(|s| s.py_2().text_sm().text_color(cx.theme().muted_foreground))"#
    }),
];

fn sections(_: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let row_height = cx.theme().metrics().table_row_height;
    let files = Table::new().child(TableBody::new().children((1..=12).map(|i| {
        row()
            .h(row_height)
            .child(TableCell::new().pl_4().child(format!("report-{i:02}.csv")))
            .child(TableCell::new().pr_4().text_right().child(format!("{i} MB")))
    })));
    let height = row_height * 2.;
    Card::new()
        .w_full()
        .max_w(px(320.))
        .gap_0()
        .title(tr("files"))
        .header_style(|s| s.border_b_1())
        .content_style(|s| s.px_0())
        .child(div().h(height).child(files).overflow_y_scrollbar())
        .footer(tr("files_detail"))
        .footer_style(|s| s.py_2().text_sm().text_color(cx.theme().muted_foreground))
        .into_any_element()
}

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let card = Card::new().id(("report", preview.index)).w_full().max_w(px(320.));
    let summary = |card: Card| card.title(tr("report")).child(tr("report_detail"));
    let report = |card: Card| card.title(tr("report")).description(tr("report_detail"));
    let details = |_: &ClickEvent, w: &mut Window, cx: &mut App| note(tr("details"), w, cx);
    match preview.index {
        0 if preview.compact => report(card.small()),
        0 => report(card),
        8 => card
            .title(tr("storage_title"))
            .description(tr("storage_used"))
            .child(
                treen::Progress::new("storage")
                    .accessibility_label(tr("storage_title"))
                    .fraction(0.76),
            )
            .footer(treen::Typography::muted(tr("storage_left"))),
        1 => summary(card.small()),
        2 => summary(card.spacing(px(24.))),
        3 => report(card).footer(preview.trigger("view").small().on_click(details)),
        4 => report(card)
            .action(Button::copy("copy", tr("report")))
            .child(
                h_flex().child(
                    preview
                        .trigger("save")
                        .small()
                        .on_click(|_, w, cx| note(tr("saved"), w, cx)),
                ),
            )
            .on_click(details),
        5 => card
            .title_slot(
                h_flex()
                    .gap_2()
                    .child(text!(tr("report")))
                    .child(Badge::secondary().label(tr("pending"))),
            )
            .description_slot(
                h_flex()
                    .gap_1()
                    .child(Icon::new(IconName::FileText).small())
                    .child(text!(tr("report_detail"))),
            ),
        6 => report(
            card.shadow(soft_shadow(cx))
                .cover(img("dawn.png").h(px(120.)).object_fit(ObjectFit::Cover)),
        ),
        _ => summary(card),
    }
    .into_any_element()
}
