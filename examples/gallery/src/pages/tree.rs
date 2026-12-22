//! Tree examples use independent viewports. Build the large collection only on its detail page.

use std::cell::OnceCell;

use treen::gpui::*;
use treen::menu::PopupMenuItem;
use treen::theme::ActiveTheme as _;
use treen::tree::{self, ListItem, TreeItem, TreeState};
use treen::{Checkbox, Icon, IconName, Sizable as _};

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, cx| p.examples.usage_tree.render(0, true, cx),
    |_| {
        r#"use treen::tree::{self, ListItem, TreeItem, TreeState};

let files = TreeItem::new("files", "文件")
    .expanded(true)
    .child(TreeItem::new("photo", "照片"));
let tree = cx.new(|cx| TreeState::new(cx).items(vec![files]));
tree::tree(&tree, |i, entry, _, _, _| {
    ListItem::new(i).child(entry.item().label.clone())
})"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.expanded", render, |_| {
        r#"use treen::tree::{self, ListItem, TreeItem, TreeState};

let files = TreeItem::new("files", "文件").expanded(true)
    .child(TreeItem::new("photo", "照片"));
let tree = cx.new(|cx| TreeState::new(cx).items(vec![files]));
tree::tree(&tree, |_, entry, _, _, _| {
    ListItem::new(entry.item().id.clone())
        .pl(px(16. * entry.depth() as f32))
        .child(entry.item().label.clone())
})"#
    }),
    variant("examples.collapsed", render, |_| {
        r#"use treen::tree::TreeItem;

TreeItem::new("files", "文件")
    .expanded(false)
    .child(TreeItem::new("photo", "照片"))"#
    }),
    variant("examples.permissions", render, |_| {
        r#"let allowed = [true, false];
let all_allowed = allowed.iter().all(|&value| value);
let some_allowed = allowed.iter().any(|&value| value);
Checkbox::new("allowed")
    .checked(all_allowed)
    .indeterminate(some_allowed && !all_allowed)"#
    }),
    variant("examples.disabled_item", render, |_| {
        r#"use treen::tree::TreeItem;

TreeItem::new("video", "视频").disabled(true)"#
    }),
    variant("examples.context_menu", render, |_| {
        r#"use treen::tree::{self, ListItem, TreeItem, TreeState};
use treen::menu::PopupMenuItem;

let files = TreeItem::new("files", "文件");
let tree = cx.new(|cx| TreeState::new(cx).items(vec![files]));
tree::tree(&tree, |i, entry, _, _, _| {
    ListItem::new(i).child(entry.item().label.clone())
})
    .toggle_on_click(false)
    .context_menu(|_, _, menu, _, _| {
        menu.item(PopupMenuItem::new("详情").icon(IconName::Info))
    })"#
    }),
    variant("examples.many_devices", render, |_| {
        r#"use treen::tree::TreeItem;

TreeItem::new("devices", "设备列表").expanded(true)
    .children((1..=10_000).map(|i| {
        let id = format!("DV-{i:05}");
        TreeItem::new(id.clone(), id)
    }))"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let compact = preview.compact;
    let i = preview.index;
    preview.examples.trees.render(i, compact, cx)
}

const DEVICES: usize = 10_000;
const ACTIONS: [&str; 3] = ["upload", "download", "remove"];

#[derive(Default)]
pub(crate) struct Trees {
    pub(crate) states: [OnceCell<Entity<TreeState>>; 6],
    pub(crate) allowed: [bool; 3],
}

fn files() -> TreeItem {
    TreeItem::new("files", tr("files"))
        .child(TreeItem::new("photo", tr("photo")))
        .child(TreeItem::new("video", tr("video")))
        .expanded(true)
}

fn root(index: usize) -> TreeItem {
    match index {
        0 => files().child(TreeItem::new("audio", tr("audio"))),
        1 => files().expanded(false),
        2 => TreeItem::new("access", tr("access"))
            .expanded(true)
            .children(ACTIONS.map(|key| TreeItem::new(key, tr(key)))),
        3 => TreeItem::new("files", tr("files"))
            .expanded(true)
            .children(["photo", "video", "audio"].map(|key| TreeItem::new(key, tr(key)).disabled(key == "video"))),
        4 => TreeItem::new("workspace", tr("title_sample"))
            .child(files())
            .expanded(true),
        _ => TreeItem::new("devices", tr("devices"))
            .expanded(true)
            .children((1..=DEVICES).map(|i| {
                let id: SharedString = format!("DV-{i:05}").into();
                TreeItem::new(id.clone(), id)
            })),
    }
}

impl Trees {
    fn render(&self, index: usize, compact: bool, cx: &mut Context<Gallery>) -> AnyElement {
        let state = self.states[index].get_or_init(|| cx.new(|cx| TreeState::new(cx).items(vec![root(index)])));
        let tree = state.clone();
        let view = cx.weak_entity();
        let allowed = self.allowed;
        let row_height = px(32.);
        let mut widget = tree::tree(state, move |n, entry, _, _, cx| {
            let key = entry.item().id.clone();
            let name = entry.item().label.clone();
            let mut content = div()
                .flex()
                .items_center()
                .gap(cx.theme().space().sm)
                .pl(px(16. * entry.depth() as f32));
            let icon = if entry.is_folder() {
                let open = entry.is_expanded();
                let chevron = Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .small();
                let disclosure = if index == 4 {
                    tree::disclosure(&tree, entry).cursor_pointer()
                } else {
                    div().id("disclosure")
                };
                content = content.child(disclosure.w(px(14.)).flex_none().child(chevron));
                IconName::Folder
            } else {
                content = content.child(div().w(px(14.)).flex_none());
                IconName::File
            };
            if index == 2 {
                let action = n.checked_sub(1);
                let all = allowed.iter().all(|&a| a);
                let some = allowed.iter().any(|&a| a);
                let view = view.clone();
                content = content.child(
                    Checkbox::new("allowed")
                        .accessibility_label(name.clone())
                        .checked(action.map_or(all, |i| allowed[i]))
                        .indeterminate(action.is_none() && some && !all)
                        .on_change(move |on, _, cx| {
                            _ = view.update(cx, |view, cx| {
                                let values = &mut view.examples.trees.allowed;
                                if let Some(i) = action {
                                    values[i] = *on;
                                } else {
                                    values.fill(*on);
                                }
                                cx.notify();
                            });
                        }),
                );
            } else {
                content = content.child(Icon::new(icon).small().text_color(cx.theme().muted_foreground));
            }
            ListItem::new(key).h(row_height).py_0().child(content.child(name))
        })
        .accessibility_label(tr(if index == 2 {
            "access"
        } else if index == 5 {
            "devices"
        } else {
            "files"
        }));
        if index == 4 {
            widget = widget.toggle_on_click(false).context_menu(|_, entry, menu, _, _| {
                let label = entry.item().label.clone();
                menu.item(
                    PopupMenuItem::new(tr("details"))
                        .icon(IconName::Info)
                        .on_click(move |_, w, cx| {
                            treen::push_notification(w, treen::Notification::info(label.clone()), cx)
                        }),
                )
            });
        }
        let rows = if compact { 3. } else { 4. };
        div()
            .w_full()
            .max_w(px(224.))
            .h(row_height * rows)
            .child(widget)
            .into_any_element()
    }
}
