mod layout;
mod navigation;
mod nested;
mod sections;
mod suffix;
mod virtual_list;

use super::{Sidebar, SidebarItem};
use crate::tests::{accessibility_nodes, press, themed_app};
use crate::{ActiveTheme as _, IconName, Size};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, IntoElement, Modifiers, ParentElement, Pixels, Render, ScrollDelta, ScrollEvent, ScrollHandle, Styled,
    Window, canvas, div, point, px,
};
use std::{cell::Cell, rc::Rc};
use treen_base::test_support::key_down;

#[derive(Default)]
struct Navigation {
    rows: Vec<&'static str>,
    collapsed: bool,
    files_disabled: bool,
    opened: Vec<&'static str>,
    scroll: ScrollHandle,
}

impl Render for Navigation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let destination = |name: &'static str| {
            SidebarItem::new(name, name)
                .icon(IconName::Folder)
                .active(name == "Files")
                .disabled(name == "Locked" || (name == "Files" && self.files_disabled))
                .on_click(cx.listener(move |this, _, _, _| this.opened.push(name)))
        };
        Sidebar::new("nav")
            .accessibility_label("Workspace")
            .collapsed(self.collapsed)
            .track_scroll(&self.scroll)
            .h(px(188.))
            .group("Project", self.rows.iter().copied().map(destination))
            .child(div().h(px(120.)))
            .item(destination("Archive").badge("3"))
            .footer(
                Sidebar::toggle_button("toggle", self.collapsed).on_click(cx.listener(|this, _, _, cx| {
                    this.collapsed = !this.collapsed;
                    cx.notify();
                })),
            )
    }
}
