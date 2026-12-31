use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::theme::{ActiveTheme as _, StatusColor};

use treen::{Icon, IconName, Sidebar, SidebarItem};

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |_, _| {
        let files = SidebarItem::new("files", "Files").icon(IconName::Folder).active(true);
        Sidebar::new("sidebar").item(files).into_any_element()
    },
    |_| {
        r#"use treen::{IconName, Sidebar, SidebarItem};

let files = SidebarItem::new("files", "Files")
    .icon(IconName::Folder)
    .active(true);
Sidebar::new("sidebar").item(files)"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"let item = |id: &'static str, label: &'static str, icon| {
    SidebarItem::new(id, label).icon(icon).active(self.page == id)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.page = id;
            cx.notify();
        }))
};
Sidebar::new("settings").items([
    item("general", "通用", IconName::Settings),
    item("access", "权限", IconName::Shield),
    item("files", "文件", IconName::Folder),
])"#
    }),
    variant("examples.with_status", render, |_| {
        r#"use treen::{Icon, IconName, Sidebar, SidebarItem, prelude::*};
use treen::theme::StatusColor;

Sidebar::new("sections").group("设置", [
    SidebarItem::new("general", "通用").icon(IconName::Settings).active(true)
        .suffix(Icon::new(IconName::Check).text_color(cx.theme().status(StatusColor::Success).text)),
    SidebarItem::new("access", "权限").icon(IconName::Shield).disabled(true)
        .suffix(Icon::new(IconName::Lock)),
    SidebarItem::new("files", "文件").icon(IconName::Folder)
        .suffix_fn(|_, cx| div().size(px(6.)).rounded_full().bg(cx.theme().destructive)),
])"#
    }),
    variant("examples.collapsed", render, |_| {
        r#"use treen::{Icon, IconName, Sidebar, SidebarItem};

Sidebar::new("rail").collapsed(true).items([
    SidebarItem::new("general", "通用").icon(IconName::Settings),
    SidebarItem::new("access", "权限").icon(IconName::Shield).disabled(true)
        .suffix(Icon::new(IconName::Lock)),
    SidebarItem::new("files", "文件").icon(IconName::Folder).active(true),
])"#
    }),
    variant("examples.many_projects", projects, |_| {
        r#"use treen::prelude::*;
use treen::{IconName, Sidebar, SidebarItem};
use std::rc::Rc;

let projects: Rc<[SidebarItem]> = (0..500usize)
    .map(|i| SidebarItem::new(i, format!("项目 {}", i + 1)).icon(IconName::Folder))
    .collect();
Sidebar::virtualized("projects", projects.clone())
    .content_style(|s| s.p(cx.theme().space().s8))
    .active_index(0)"#
    }),
    variant("examples.section_styles", sections, |_| {
        r#"use treen::gpui::FontWeight;
use treen::prelude::*;
use treen::{IconName, Sidebar, SidebarItem};

let t = cx.theme();
let settings = SidebarItem::new("settings", "设置").icon(IconName::Settings);
Sidebar::new("workspace")
    .header("工作区")
    .header_style(|s| s.p(t.space().s12).font_weight(FontWeight::SEMIBOLD)
        .border_b_1().border_color(t.sidebar_border))
    .content_style(|s| s.p(t.space().s12).gap(t.space().s8))
    .group_style(|s| s.p_0())
    .group("文件", [
        SidebarItem::new("photo", "照片").icon(IconName::Image).active(true),
        SidebarItem::new("video", "视频").icon(IconName::Video),
    ])
    .group_with_style("项目", [
        SidebarItem::new("report", "周报").icon(IconName::FileText),
    ], |s| s.p(t.space().s4).rounded(t.radius().r8).bg(t.background)
        .border_1().border_color(t.sidebar_border))
    .footer(settings.into_button(false, cx))
    .footer_style(|s| s.px(t.space().s12).py(t.space().s8)
        .border_t_1().border_color(t.sidebar_border))"#
    }),
    variant("examples.nested", nested, |_| {
        r#"use treen::{IconName, Sidebar, SidebarItem, Switch, prelude::*};

let page = |id: &'static str, label: &'static str, icon: IconName| {
    SidebarItem::new(id, label).icon(icon).active(self.page == id)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.page = id;
            cx.notify();
        }))
};
let files = page("files", "文件", IconName::Folder)
    .default_expanded(true)
    .children([
        page("photo", "照片", IconName::Image).badge("3"),
        page("video", "视频", IconName::Video),
    ]);
let guides = Switch::new("guides").label("缩进引导线")
    .checked(self.guides)
    .on_change(cx.listener(|this, &show, _, cx| {
        this.guides = show;
        cx.notify();
    }));
Sidebar::new("nav")
    .content_style(|s| s.p(cx.theme().space().s8))
    .indent_guides(self.guides)
    .item(SidebarItem::new("workspace", "工作区").icon(IconName::PanelsTopLeft)
        .default_expanded(true)
        .child(files)
        .child(page("report", "周报", IconName::FileText)))
    .item(page("settings", "设置", IconName::Settings))
    .footer(guides)"#
    }),
];

fn nested(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let page = |key: &'static str, icon: IconName| {
        SidebarItem::new(key, tr(key))
            .icon(icon)
            .active(preview.examples.nested_page == key)
            .on_click(cx.listener(move |gallery, _, _, cx| {
                gallery.examples.nested_page = key;
                cx.notify();
            }))
    };
    let files = page("files", IconName::Folder)
        .default_expanded(true)
        .child(page("photo", IconName::Image).badge("3"))
        .child(page("video", IconName::Video));
    let workspace = SidebarItem::new("workspace", tr("title_sample"))
        .icon(IconName::PanelsTopLeft)
        .default_expanded(true)
        .child(files)
        .child(page("report", IconName::FileText));
    let t = cx.theme();
    let guides = treen::Switch::new("guides")
        .label(tr("examples.indent_guides"))
        .checked(preview.examples.sidebar_guides)
        .on_change(cx.listener(|gallery, &show, _, cx| {
            gallery.examples.sidebar_guides = show;
            cx.notify();
        }));
    Sidebar::new(preview.id)
        .accessibility_label(tr("examples.nested"))
        .content_style(|s| s.p(cx.theme().space().s8))
        .indent_guides(preview.examples.sidebar_guides)
        .rounded(cx.theme().radius().r8)
        .item(workspace)
        .item(page("settings", IconName::Settings))
        .footer(
            div()
                .h(t.controls().md.height)
                .px(t.space().s8)
                .pt(t.space().s8)
                .border_t_1()
                .border_color(t.sidebar_border)
                .child(guides),
        )
        .into_any_element()
}

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let page = |index, key: &'static str, icon: IconName| {
        SidebarItem::new(key, tr(key))
            .icon(icon)
            .active(preview.examples.sidebar[i] == index)
            .on_click(cx.listener(move |gallery, _, _, cx| {
                gallery.examples.sidebar[i] = index;
                cx.notify();
            }))
    };
    let sidebar = Sidebar::new(preview.id)
        .accessibility_label(tr("settings"))
        .rounded(cx.theme().radius().r8)
        .when(preview.compact, |s| s.w_full());
    if i == 0 {
        return sidebar
            .items([
                page(0, "general", IconName::Settings),
                page(1, "access", IconName::Shield),
                page(2, "files", IconName::Folder),
            ])
            .into_any_element();
    }
    let items = [
        page(0, "general", IconName::Settings)
            .suffix(Icon::new(IconName::Check).text_color(cx.theme().status(StatusColor::Success).text)),
        page(1, "access", IconName::Shield)
            .disabled(true)
            .suffix(Icon::new(IconName::Lock)),
        page(2, "files", IconName::Folder)
            .suffix_fn(|_, cx| div().size(px(6.)).rounded_full().bg(cx.theme().destructive)),
    ];
    if i == 2 {
        sidebar.collapsed(true).items(items)
    } else {
        sidebar.group(tr("settings"), items)
    }
    .into_any_element()
}

fn projects(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let items = preview.examples.projects.get_or_init(|| {
        let label = tr("project");
        (0..500usize)
            .map(|index| {
                SidebarItem::new(index, format!("{label} {}", index + 1))
                    .icon(IconName::Folder)
                    .on_click(cx.listener(move |gallery, _, _, cx| {
                        gallery.examples.active_project = index;
                        cx.notify();
                    }))
            })
            .collect()
    });
    Sidebar::virtualized(preview.id, items.clone())
        .content_style(|s| s.p(cx.theme().space().s8))
        .active_index(preview.examples.active_project)
        .accessibility_label(tr("examples.many_projects"))
        .rounded(cx.theme().radius().r8)
        .into_any_element()
}

fn sections(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let t = cx.theme();
    let page = |index, key: &'static str, icon: IconName| {
        SidebarItem::new(key, tr(key))
            .icon(icon)
            .active(preview.examples.sidebar[3] == index)
            .on_click(cx.listener(move |gallery, _, _, cx| {
                gallery.examples.sidebar[3] = index;
                cx.notify();
            }))
    };
    Sidebar::new(preview.id)
        .accessibility_label(tr("examples.section_styles"))
        .rounded(t.radius().r8)
        .header(tr("title_sample"))
        .header_style(|s| {
            s.p(t.space().s12)
                .font_weight(FontWeight::SEMIBOLD)
                .border_b_1()
                .border_color(t.sidebar_border)
        })
        .content_style(|s| s.p(t.space().s12).gap(t.space().s8))
        .group_style(|s| s.p_0())
        .group(
            tr("files"),
            [page(0, "photo", IconName::Image), page(1, "video", IconName::Video)],
        )
        .group_with_style(tr("project"), [page(2, "report", IconName::FileText)], |s| {
            s.p(t.space().s4)
                .rounded(t.radius().r8)
                .bg(t.background)
                .border_1()
                .border_color(t.sidebar_border)
        })
        .footer(page(3, "settings", IconName::Settings).into_button(false, cx))
        .footer_style(|s| {
            s.px(t.space().s12)
                .py(t.space().s8)
                .border_t_1()
                .border_color(t.sidebar_border)
        })
        .into_any_element()
}
