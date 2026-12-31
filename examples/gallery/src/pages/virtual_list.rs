use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::lists::{COUNT, PAGE_ROWS, status};
use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, _| {
        treen::virtual_list("usage", 100, &p.examples.usage_list, |i, _, _| {
            div().h(px(32.)).child(i.to_string())
        })
        .into_any_element()
    },
    |_| {
        r#"let list = treen::VirtualList::uniform();
treen::virtual_list("usage", 100, &list, |i, _, _| {
    div().h(px(32.)).child(i.to_string())
})"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.many_rows", render, |_| {
        r#"let list = treen::VirtualList::uniform();
treen::virtual_list("devices", 100_000, &list, |i, _, _| {
    div().h(px(44.)).child(format!("DV-{:06}", i + 1))
})"#
    }),
    variant("examples.compact", render, |_| {
        r#"let list = treen::VirtualList::uniform();
treen::virtual_list("devices", 100_000, &list, |i, _, _| {
    div().h(px(32.)).child(format!("DV-{:06}", i + 1))
})"#
    }),
    variant("examples.expandable_rows", render, |_| {
        r#"let list = treen::VirtualList::measured(px(44.));
let expanded = Some(0);
treen::virtual_list("devices", 200, &list, move |i, _, _| {
    let height = if expanded == Some(i) { 80. } else { 44. };
    div().h(px(height)).child(format!("DV-{:06}", i + 1))
})"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let space = cx.theme().space();
    let index = preview.index;
    let compact = preview.compact;
    let lists = &preview.examples.lists;
    // The overview leaves wheel input to the catalog and preserves the interactive positions.
    let (height, visible, count, list) = match (compact, index) {
        (true, _) => (px(32.), 3., 3, treen::VirtualList::uniform()),
        (false, 0) => (px(44.), 6., COUNT, lists.devices[index].clone()),
        (false, 1) => (px(32.), 8., COUNT, lists.devices[index].clone()),
        (false, _) => (px(44.), 6., PAGE_ROWS, lists.devices[index].clone()),
    };
    let expandable = index == 2;
    let selected = lists.selected[index];
    let (hover, active) = (
        cx.theme().background.blend(cx.theme().muted.opacity(0.5)),
        cx.theme().muted,
    );
    let view = cx.weak_entity();
    treen::virtual_list(("devices", index), count, &list, move |i, _, cx| {
        let view = view.clone();
        let label = format!("DV-{:06}", i + 1);
        let expanded = expandable && selected == Some(i);
        treen::Pressable::new(("device", i))
            .role(Role::ListItem)
            .aria_position_in_set(i + 1)
            .aria_size_of_set(count)
            .tab_stop(!compact)
            .aria_selected(selected == Some(i))
            .accessibility_label(label.clone())
            .w_full()
            .when(expandable, |d| d.aria_expanded(expanded))
            .when(!expanded, |d| d.h(height))
            .when(expanded, |d| d.py(space.s8))
            .px(space.s12)
            .flex()
            .items_center()
            .justify_between()
            .text_sm()
            .line_height(phi())
            .cursor_pointer()
            .focus_visible(|s| s.shadow(treen::focus_ring(cx)))
            .bg(if selected == Some(i) {
                active
            } else {
                transparent_black()
            })
            .hover(move |s| s.bg(hover))
            .child(if expanded {
                div()
                    .flex()
                    .flex_col()
                    .gap(space.s4)
                    .child(label)
                    .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!(
                        "{} B-{:04} · {} MB",
                        tr("batch"),
                        i / 30 + 1,
                        50 + i % 800
                    )))
                    .into_any_element()
            } else {
                label.into_any_element()
            })
            .when(index != 0, |row| row.child(status(i)))
            .on_click(move |_, _, cx| {
                view.update(cx, |gallery, cx| {
                    gallery.examples.lists.selected[index] = (!expanded).then_some(i);
                    cx.notify();
                })
                .ok();
            })
    })
    .role(Role::List)
    .h(height * visible)
    .into_any_element()
}

pub(crate) struct Lists {
    pub(crate) devices: [treen::VirtualList; 3],
    pub(crate) selected: [Option<usize>; 3],
}

impl Default for Lists {
    fn default() -> Self {
        Self {
            devices: [
                treen::VirtualList::uniform(),
                treen::VirtualList::uniform(),
                treen::VirtualList::measured(px(44.)),
            ],
            selected: [None, None, Some(0)],
        }
    }
}
