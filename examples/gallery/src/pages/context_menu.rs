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

fn target(p: Preview, cx: &App) -> Stateful<Div> {
    let t = cx.theme();
    let label = tr("context_target");
    div()
        .id(p.id)
        .focusable()
        .tab_stop(!p.compact)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .w(px(220.))
        .h(if p.compact { px(56.) } else { px(96.) })
        .rounded(t.radius().r8)
        .border_1()
        .border_color(t.border)
        .focus_visible(|s| s.border_color(t.ring))
        .text_sm()
        .text_color(t.muted_foreground)
        .child(label)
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
];
