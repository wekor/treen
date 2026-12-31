//! Button-triggered menus.

use treen::gpui::*;
use treen::{DropdownMenu as _, DropdownMenuItem, DropdownMenuSub, IconName};

use super::{
    Variant,
    menu::{basic, command, share},
    note, variant,
};
use crate::tr;

actions!(gallery_menu, [EditExample]);

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, _| {
        p.trigger("more")
            .dropdown_menu(|m, _, _| m.item(command("edit")))
            .into_any_element()
    },
    |_| {
        r#"use treen::{Button, DropdownMenu as _, DropdownMenuItem};

Button::new("menu").label("更多").dropdown_menu(|menu, _, _| {
    menu.item(DropdownMenuItem::new("编辑"))
})"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.default",
        |p, _| {
            p.trigger("open_menu")
                .outline()
                .dropdown_caret(true)
                .dropdown_menu(basic)
                .into_any_element()
        },
        |_| {
            r#"use treen::{Button, DropdownMenu as _, DropdownMenuItem};

Button::new("menu").outline().label("打开菜单").dropdown_caret(true)
    .dropdown_menu(|menu, _, _| {
        menu.item(DropdownMenuItem::new("编辑"))
            .item(DropdownMenuItem::new("复制"))
            .separator()
            .item(DropdownMenuItem::new("删除").destructive())
    })"#
        },
    ),
    variant(
        "examples.with_icons",
        |p, _| {
            let trigger = p.trigger("more").dropdown_caret(true).dropdown_menu(|menu, _, _| {
                menu.item(
                    DropdownMenuItem::new(tr("edit"))
                        .icon(IconName::Pencil)
                        .action(EditExample),
                )
                .item(command("copy").icon(IconName::Copy))
                .separator()
                .item(command("remove").destructive())
            });
            div()
                .on_action(|_: &EditExample, w, cx| note(tr("edit"), w, cx))
                .child(trigger)
                .into_any_element()
        },
        |_| {
            r#"use treen::{Button, DropdownMenu as _, DropdownMenuItem, IconName};

Button::new("menu").outline().label("打开菜单").dropdown_caret(true)
    .dropdown_menu(|menu, _, _| {
        menu.item(DropdownMenuItem::new("编辑").icon(IconName::Pencil))
            .item(DropdownMenuItem::new("复制").icon(IconName::Copy))
            .separator()
            .item(DropdownMenuItem::new("删除").destructive())
    })"#
        },
    ),
    variant(
        "examples.disabled_item",
        |p, _| {
            p.trigger("open_menu")
                .outline()
                .dropdown_caret(true)
                .dropdown_menu(|menu, _, _| {
                    menu.item(command("edit").disabled(true))
                        .item(command("copy"))
                        .separator()
                        .item(command("remove").destructive())
                })
                .into_any_element()
        },
        |_| {
            r#"use treen::{Button, DropdownMenu as _, DropdownMenuItem};

Button::new("menu").outline().label("打开菜单").dropdown_caret(true)
    .dropdown_menu(|menu, _, _| {
        menu.item(DropdownMenuItem::new("编辑").disabled(true))
            .item(DropdownMenuItem::new("复制"))
            .separator()
            .item(DropdownMenuItem::new("删除").destructive())
    })"#
        },
    ),
    variant(
        "examples.submenu",
        |p, _| {
            p.trigger("open_menu")
                .outline()
                .dropdown_caret(true)
                .dropdown_menu(|menu, _, _| {
                    menu.item(command("edit"))
                        .item(DropdownMenuSub::new(tr("share"), share))
                })
                .into_any_element()
        },
        |_| {
            r#"use treen::{Button, DropdownMenu as _, DropdownMenuItem, DropdownMenuSub};

Button::new("menu").outline().label("打开菜单").dropdown_caret(true)
    .dropdown_menu(|menu, _, _| {
        menu.item(DropdownMenuItem::new("编辑"))
            .item(DropdownMenuSub::new("分享", |menu, _, _| {
                menu.item(DropdownMenuItem::new("邮件"))
                    .item(DropdownMenuItem::new("复制链接"))
                    .separator()
                    .item(DropdownMenuSub::new("更多", |menu, _, _| {
                        menu.item(DropdownMenuItem::new("下载"))
                            .item(DropdownMenuItem::new("同步"))
                    }))
            }))
    })"#
        },
    ),
];
