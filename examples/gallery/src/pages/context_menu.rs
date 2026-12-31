//! Right-click and Shift+F10 on the same focusable surface.

use treen::gpui::*;
use treen::theme::ActiveTheme as _;
use treen::{ContextMenu as _, ContextMenuSub};

use super::{
    Preview, Variant,
    menu::{basic, command, share},
    variant,
};
use crate::tr;

fn surface(p: Preview, cx: &App) -> Stateful<Div> {
    let t = cx.theme();
    let label = tr("context_target");
    div()
        .id(p.id)
        .focusable()
        .tab_stop(!p.compact)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .gap(t.space().s12)
        .p(t.space().s12)
        .rounded(t.radius().r8)
        .border_1()
        .border_color(t.border)
        .focus_visible(|s| s.border_color(t.ring))
}

fn target(p: Preview, cx: &App) -> Stateful<Div> {
    surface(p, cx)
        .w_full()
        .max_w(px(288.))
        .h(px(80.))
        .child(treen::Typography::muted(tr("context_target")))
}

fn file(p: Preview, cx: &App) -> Stateful<Div> {
    surface(p, cx)
        .child(img("dawn.png").size(px(44.)).rounded_md().object_fit(ObjectFit::Cover))
        .child(
            treen::v_flex()
                .gap_1()
                .child(text!("dawn.png"))
                .child(treen::Typography::muted(tr("context_target"))),
        )
}

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| {
        target(p, cx)
            .context_menu(|m, _, _| m.item(command("edit")))
            .into_any_element()
    },
    |_| {
        r#"use treen::{ContextMenu as _, ContextMenuItem, prelude::*};

div().id("target").focusable().tab_stop(true)
    .child("在这里点击右键")
    .context_menu(|menu, _, _| {
        menu.item(ContextMenuItem::new("编辑"))
    })"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.default",
        |p, cx| target(p, cx).context_menu(basic).into_any_element(),
        |_| {
            r#"use treen::{ContextMenu as _, ContextMenuItem, prelude::*};

div().id("target").focusable().tab_stop(true)
    .w_full().max_w(px(288.)).h(px(80.))
    .flex().items_center().justify_center()
    .border_1().border_color(cx.theme().border).rounded_lg()
    .child("在这里点击右键")
    .context_menu(|menu, _, _| {
        menu.item(ContextMenuItem::new("编辑"))
            .item(ContextMenuItem::new("复制"))
            .separator()
            .item(ContextMenuItem::new("删除").destructive())
    })"#
        },
    ),
    variant(
        "examples.submenu",
        |p, cx| {
            target(p, cx)
                .context_menu(|menu, _, _| menu.item(command("edit")).item(ContextMenuSub::new(tr("share"), share)))
                .into_any_element()
        },
        |_| {
            r#"use treen::{ContextMenu as _, ContextMenuItem, ContextMenuSub, prelude::*};

div().id("target").focusable().tab_stop(true)
    .child("在这里点击右键")
    .context_menu(|menu, _, _| {
        menu.item(ContextMenuItem::new("编辑"))
            .item(ContextMenuSub::new("分享", |menu, _, _| {
                menu.item(ContextMenuItem::new("邮件"))
                    .item(ContextMenuItem::new("复制链接"))
                    .separator()
                    .item(ContextMenuSub::new("更多", |menu, _, _| {
                        menu.item(ContextMenuItem::new("下载"))
                            .item(ContextMenuItem::new("同步"))
                    }))
            }))
    })"#
        },
    ),
    variant(
        "examples.file_menu",
        |p, cx| file(p, cx).context_menu(basic).into_any_element(),
        |_| {
            r#"use treen::{ContextMenu as _, ContextMenuItem, Typography, prelude::*, v_flex};
use treen::gpui::{ObjectFit, StyledImage, img};

div().id("target").focusable().tab_stop(true)
    .flex().items_center().gap_3().p_3()
    .child(img("dawn.png").size(px(44.)).rounded_md().object_fit(ObjectFit::Cover))
    .child(v_flex().gap_1()
        .child(text!("dawn.png"))
        .child(Typography::muted("在这里点击右键")))
    .context_menu(|menu, _, _| {
        menu.item(ContextMenuItem::new("编辑"))
            .item(ContextMenuItem::new("复制"))
            .separator()
            .item(ContextMenuItem::new("删除").destructive())
    })"#
        },
    ),
];
