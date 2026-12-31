use treen::gpui::*;
use treen::theme::ActiveTheme as _;
use treen::{Card, Tab, TabBar, TabVariant};

use super::{Preview, Variant, controls, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |_, _| {
        TabBar::new("tabs")
            .children(["general", "access"].map(tr))
            .panel(|index, _, _| tr(["settings", "team_members"][index]))
            .into_any_element()
    },
    |_| {
        r#"treen::TabBar::new("tabs")
    .children(["通用", "权限"])
    .panel(|index, _, _| ["设置", "团队成员"][index])"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.default",
        |p, cx| {
            bar(&p, p.id, cx)
                .children(["all", "pending", "done"].map(tr))
                .into_any_element()
        },
        |_| {
            r#"treen::TabBar::new("files")
    .children(["全部", "待处理", "已完成"])"#
        },
    ),
    variant("examples.tab_styles", styles, |_| {
        r#"use treen::gpui::{ParentElement, Styled, div};
use treen::{Tab, TabBar, TabVariant};

let styles = [
    TabVariant::Segmented, TabVariant::Underline, TabVariant::Pill,
    TabVariant::Outline, TabVariant::Plain, TabVariant::Folder,
];
let selected = window.use_keyed_state("selection", cx, |_, _| 1usize);

div().flex().flex_col().items_start().gap_3()
    .children(styles.into_iter().enumerate().map(|(i, style)| {
        let selected = selected.clone();
        TabBar::new(("tabs", i)).with_variant(style)
            .selected_index(*selected.read(cx))
            .child(Tab::new().label("全部").count(128))
            .child(Tab::new().label("待处理").count(12))
            .child(Tab::new().label("已完成").count(116))
            .on_select(move |&index, _, cx| {
                selected.update(cx, |current, cx| {
                    *current = index;
                    cx.notify();
                });
            })
    }))"#
    }),
    variant(
        "examples.with_disabled_tab",
        |p, cx| {
            let [all, pending, done] = items();
            bar(&p, p.id, cx)
                .children([all, pending, done.disabled(true)])
                .into_any_element()
        },
        |_| {
            r#"use treen::{Tab, TabBar};

TabBar::new("tabs").selected_index(1)
    .child(Tab::new().id("all").label("全部"))
    .child(Tab::new().id("pending").label("待处理"))
    .child(Tab::new().id("done").label("已完成").disabled(true))"#
        },
    ),
    variant(
        "examples.tabs_full_width",
        |p, cx| {
            let [all, pending, done] = items();
            bar(&p, p.id, cx)
                .w_full()
                .children([all.count(128), pending.count(12), done.count(None)])
                .into_any_element()
        },
        |_| {
            r#"use treen::gpui::Styled;
use treen::{Tab, TabBar};

// Pass `None` while a count is still loading.
TabBar::new("tabs").w_full().selected_id("all")
    .child(Tab::new().id("all").label("全部").count(128))
    .child(Tab::new().id("pending").label("待处理").count(12))
    .child(Tab::new().id("done").label("已完成").count(None))"#
        },
    ),
    variant(
        "examples.tab_counts",
        |p, _| {
            let [all, pending, done] = items();
            TabBar::new(p.id)
                .w_full()
                .children([all.count(12), pending.count(3), done.count(9)])
                .panel(|index, _, _| {
                    div().text_center().child(treen::Typography::muted(tr([
                        "activity_all",
                        "activity_open",
                        "activity_done",
                    ][index])))
                })
                .into_any_element()
        },
        |_| {
            r#"use treen::{Tab, TabBar, Typography, prelude::*};

TabBar::new("files").w_full()
    .child(Tab::new().label("全部").count(12))
    .child(Tab::new().label("待处理").count(3))
    .child(Tab::new().label("已完成").count(9))
    .panel(|index, _, _| {
        let text = ["本周更新了 12 份文件。", "3 份文件等待审核。", "9 份文件已完成审核。"];
        div().text_center().child(Typography::muted(text[index]))
    })"#
        },
    ),
    variant(
        "examples.tabs_panel",
        |p, _| settings(p.id, Axis::Horizontal),
        |_| {
            r#"use treen::{Card, IconName, Tab, TabBar};

TabBar::new("settings").accessibility_label("设置")
    .default_selected_index(1)
    .child(Tab::new().icon(IconName::Settings).label("通用"))
    .child(Tab::new().icon(IconName::Lock).label("权限"))
    .child(Tab::new().icon(IconName::Folder).label("文件"))
    .panel(|index, _, _| {
        let title = ["通用", "权限", "文件"][index];
        let text = ["项目名称、语言和外观。", "只有团队成员可以查看此项目。", "文件存储在本机。"][index];
        Card::new().small().title(title).description(text)
    })"#
        },
    ),
    variant(
        "examples.tabs_vertical",
        |p, _| settings(p.id, Axis::Vertical),
        |_| {
            r#"use treen::gpui::Axis;
use treen::{Card, IconName, Tab, TabBar, TabVariant};

TabBar::new("settings").accessibility_label("设置")
    .axis(Axis::Vertical).with_variant(TabVariant::Underline)
    .activate_on_focus(true).loop_focus(false)
    .child(Tab::new().icon(IconName::Settings).label("通用"))
    .child(Tab::new().icon(IconName::Lock).label("权限"))
    .child(Tab::new().icon(IconName::Folder).label("文件"))
    .panel(|index, _, _| {
        let title = ["通用", "权限", "文件"][index];
        let text = ["项目名称、语言和外观。", "只有团队成员可以查看此项目。", "文件存储在本机。"][index];
        Card::new().small().title(title).description(text)
    })"#
        },
    ),
];

fn settings(id: &'static str, axis: Axis) -> AnyElement {
    let bar = TabBar::new(id)
        .accessibility_label(tr("settings"))
        .axis(axis)
        .children(controls().map(|(key, icon)| Tab::new().icon(icon).label(tr(key))));
    let bar = match axis {
        Axis::Horizontal => bar.default_selected_index(1),
        Axis::Vertical => bar
            .with_variant(TabVariant::Underline)
            .activate_on_focus(true)
            .loop_focus(false),
    };
    bar.panel(|index, _, _| {
        let text = ["examples.tab_general_detail", "access_detail", "files_detail"][index];
        Card::new().small().title(tr(controls()[index].0)).description(tr(text))
    })
    .into_any_element()
}

fn items() -> [Tab; 3] {
    ["all", "pending", "done"].map(|key| Tab::new().id(key).label(tr(key)))
}

fn bar(preview: &Preview, id: impl Into<ElementId>, cx: &mut Context<Gallery>) -> TabBar {
    let i = preview.index;
    TabBar::new(id)
        .selected_index(preview.examples.tabs[i])
        .on_select(cx.listener(move |this, &index: &usize, _, cx| {
            this.examples.tabs[i] = index;
            cx.notify();
        }))
}

fn styles(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let styles = [
        (TabVariant::Segmented, "examples.tab_segmented"),
        (TabVariant::Underline, "examples.tab_underline"),
        (TabVariant::Pill, "examples.tab_pill"),
        (TabVariant::Outline, "examples.outline"),
        (TabVariant::Plain, "examples.text_only"),
        (TabVariant::Folder, "examples.tab_folder"),
    ];
    let muted = cx.theme().muted_foreground;
    let space = cx.theme().space();
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(space.s12)
        .children(styles.into_iter().map(|(style, key)| {
            let [all, pending, done] = items();
            div()
                .flex()
                .items_center()
                .gap(space.s12)
                .child(div().flex_none().w(px(88.)).text_sm().text_color(muted).child(tr(key)))
                .child(bar(&preview, key, cx).with_variant(style).children([
                    all.count(128),
                    pending.count(12),
                    done.count(116),
                ]))
        }))
        .into_any_element()
}
