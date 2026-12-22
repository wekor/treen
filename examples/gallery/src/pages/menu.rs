use treen::IconName;
use treen::gpui::*;
use treen::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};

use super::{Preview, Variant, note, variant};
use crate::{Gallery, tr};

actions!(gallery_menu, [EditExample]);

pub(crate) const USAGE: Variant = variant("usage", render, |_| {
    r#"use treen::menu::{DropdownMenu as _, PopupMenuItem};

Button::new("menu").label("更多").dropdown_menu(|menu, _, _| {
    menu.item(PopupMenuItem::new("编辑"))
})"#
});

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"use treen::menu::{DropdownMenu as _, PopupMenuItem};

Button::new("menu").label("更多").dropdown_caret(true)
    .dropdown_menu(|menu, _, _| {
        menu.item(PopupMenuItem::new("编辑"))
            .item(PopupMenuItem::new("复制"))
            .separator()
            .item(PopupMenuItem::new("删除").destructive())
    })"#
    }),
    variant("examples.with_icons", render, |_| {
        r#"use treen::menu::{DropdownMenu as _, PopupMenuItem};

Button::new("menu").label("更多").dropdown_caret(true)
    .dropdown_menu(|menu, _, _| {
        menu.item(PopupMenuItem::new("编辑").icon(IconName::Pencil))
            .item(PopupMenuItem::new("复制").icon(IconName::Copy))
            .separator()
            .item(PopupMenuItem::new("删除").destructive())
    })"#
    }),
    variant("examples.disabled_item", render, |_| {
        r#"use treen::menu::{DropdownMenu as _, PopupMenuItem};

Button::new("menu").label("更多").dropdown_caret(true)
    .dropdown_menu(|menu, _, _| {
        menu.item(PopupMenuItem::new("编辑").disabled(true))
            .item(PopupMenuItem::new("复制"))
            .separator()
            .item(PopupMenuItem::new("删除").destructive())
    })"#
    }),
    variant("examples.context_menu", render, |_| {
        r#"use treen::Button;
use treen::menu::{ContextMenuExt as _, PopupMenuItem};

div().context_menu(|menu, _, _| {
    menu.item(PopupMenuItem::new("编辑"))
}).child(Button::new("more").label("更多"))"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let entries = move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
        let mut menu = menu;
        for (label, icon) in [("edit", IconName::Pencil), ("copy", IconName::Copy)] {
            let mut item = PopupMenuItem::new(tr(label)).disabled(i == 2 && label == "edit");
            if i == 1 {
                item = item.icon(icon);
            }
            let item = if i == 1 && label == "edit" {
                item.action(EditExample)
            } else {
                item.on_click(move |_, w, cx| note(tr(label), w, cx))
            };
            menu = menu.item(item);
        }
        menu.separator().item(
            PopupMenuItem::new(tr("remove"))
                .destructive()
                .on_click(|_, w, cx| note(tr("remove"), w, cx)),
        )
    };
    if i == 3 {
        div()
            .context_menu(entries)
            .child(preview.trigger("more").on_click(move |event, w, cx| {
                let menu = PopupMenu::build(w, cx, entries);
                treen::menu::open_context_menu(event.position(), menu, w, cx);
            }))
            .into_any_element()
    } else {
        let trigger = preview.trigger("more").dropdown_caret(true).dropdown_menu(entries);
        div()
            .on_action(|_: &EditExample, w, cx| note(tr("edit"), w, cx))
            .child(trigger)
            .into_any_element()
    }
}
