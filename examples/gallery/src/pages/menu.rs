//! Both entry points can use the same localized commands and lazy submenu.

use treen::gpui::{Context, Window};
use treen::menu::{PopupMenu, PopupMenuItem, PopupMenuSub};

use super::note;
use crate::tr;

pub(super) fn command(key: &str) -> PopupMenuItem {
    let label = tr(key);
    PopupMenuItem::new(label.clone()).on_click(move |_, w, cx| note(label, w, cx))
}

pub(super) fn basic(menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>) -> PopupMenu {
    menu.item(command("edit"))
        .item(command("copy"))
        .separator()
        .item(command("remove").destructive())
}

pub(super) fn share(menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>) -> PopupMenu {
    menu.item(command("email"))
        .item(command("copy_link"))
        .separator()
        .item(PopupMenuSub::new(tr("more"), |menu, _, _| {
            menu.item(command("download")).item(command("sync"))
        }))
}
