//! Sidebar, theme selection and header actions.

use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::rust_i18n;
use treen::theme::{ActiveTheme as _, ThemeAppearance};
use treen::{Button, ButtonVariants as _, Icon, IconName, Sidebar, SidebarItem, Sizable as _, Switch, VirtualSidebar};

use super::{Component, Examples, Gallery};
use crate::{TITLE, tr};

impl Gallery {
    pub(super) fn nav_items(items: &[Component], cx: &Context<Self>) -> std::rc::Rc<[SidebarItem]> {
        items
            .iter()
            .map(|&item| {
                SidebarItem::new(item.title(), SharedString::new_static(item.title()))
                    .icon(item.icon())
                    .on_click(cx.listener(move |this, _, _, cx| this.navigate(Some(item), cx)))
            })
            .collect()
    }

    pub(super) fn active_index(&self) -> Option<usize> {
        let page = self.page?;
        self.filtered.iter().position(|item| *item == page)
    }

    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> VirtualSidebar {
        let t = cx.theme();
        let collapsed = self.sidebar_collapsed;
        let height = t.controls().md.height;
        let trigger = Sidebar::toggle_button("toggle-navigation", collapsed).on_click(cx.listener(|this, _, w, cx| {
            if this.search.read(cx).focus_handle(cx).is_focused(w) {
                w.blur(cx);
            }
            this.sidebar_collapsed = !this.sidebar_collapsed;
            cx.notify();
        }));
        let header = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(t.space().s8)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.space().s8)
                    .h(height)
                    .child(
                        Icon::from_path("mark.svg")
                            .size(t.icon().i16)
                            .text_color(t.sidebar_primary_foreground)
                            .with_background(height, t.sidebar_primary)
                            .rounded(t.radius().r8),
                    )
                    .when(!collapsed, |d| {
                        d.child(
                            div()
                                .truncate()
                                .text_base()
                                .font_weight(FontWeight::MEDIUM)
                                .child(TITLE),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(height)
                    .gap(t.space().s8)
                    .when(collapsed, |d| d.w(height).justify_center())
                    .when(!collapsed, |d| {
                        d.child(
                            div().flex_1().min_w_0().child(
                                treen::search_input(&self.search, cx)
                                    .cleanable(true)
                                    .accessibility_label(tr("search")),
                            ),
                        )
                    })
                    .child(trigger),
            )
            .child(
                SidebarItem::new("all-components", tr("all_components"))
                    .icon(IconName::LayoutGrid)
                    .active(self.page.is_none())
                    .on_click(cx.listener(|this, _, w, cx| {
                        if !this.search.read(cx).value().is_empty() {
                            this.search.update(cx, |field, cx| field.replace_all("", w, cx));
                        }
                        this.navigate(None, cx);
                    }))
                    .badge(self.filtered.len().to_string())
                    .into_button(collapsed, cx),
            )
            .child(div().w_full().h(px(1.)).bg(t.sidebar_border));
        let label = tr("dark_mode");
        let toggle = Switch::new("dark-mode")
            .checked(t.is_dark())
            .accessibility_label(label.clone())
            .on_change(|&dark, _, cx| {
                let mode = if dark {
                    ThemeAppearance::Dark
                } else {
                    ThemeAppearance::Light
                };
                super::apply_gallery_theme(mode, cx);
            });
        let footer = div()
            .w_full()
            .h(height + t.space().s8)
            .flex()
            .items_center()
            .border_t_1()
            .border_color(t.sidebar_border)
            .pt(t.space().s8)
            .when(collapsed, |d| d.w(height).justify_center())
            .when(!collapsed, |d| {
                d.px(t.space().s8)
                    .gap(t.space().s8)
                    .text_sm()
                    .child(
                        Icon::new(if t.is_dark() { IconName::Moon } else { IconName::Sun })
                            .with_size(treen::Size::Medium),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(label))
            })
            .child(toggle);
        Sidebar::virtualized("component-navigation", self.nav_items.clone())
            .when_some(self.active_index(), |bar, index| bar.active_index(index))
            .accessibility_label(tr("all_components"))
            .collapsed(collapsed)
            .track_scroll(&self.nav)
            .header(header)
            .content_style(|s| s.p(t.space().s8))
            .footer(footer)
    }

    pub(super) fn header(&self, cx: &mut Context<Self>) -> Div {
        let t = cx.theme();
        let muted = t.muted_foreground;
        let title = self
            .page
            .map_or_else(|| tr("all_components"), |item| item.title().into());
        let description = self.page.map_or_else(|| tr("catalog_intro"), Component::description);
        let head = div()
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap(t.space().s12)
            .child(treen::Typography::h1(title).font_weight(FontWeight::SEMIBOLD));
        let mut actions = div().flex().items_center().gap(t.space().s4).flex_none();
        if let Some(at) = self.active_index() {
            for (id, icon, index) in [
                ("previous", IconName::ChevronLeft, at.checked_sub(1)),
                ("next", IconName::ChevronRight, Some(at + 1)),
            ] {
                if let Some(item) = index.and_then(|ix| self.filtered.get(ix)).copied() {
                    actions = actions.child(
                        Button::new(id)
                            .outline()
                            .small()
                            .icon(icon)
                            .tooltip(item.title())
                            .on_click(cx.listener(move |this, _, w, cx| this.open(Some(item), w, cx))),
                    );
                }
            }
        }
        let en = &*rust_i18n::locale() == "en";
        let language = Button::new("language")
            .small()
            .ghost()
            .icon(IconName::Languages)
            .label(tr("language"))
            .on_click(cx.listener(move |this, _, w, cx| {
                treen::set_locale(if en { "zh-CN" } else { "en" }, cx);
                this.search
                    .update(cx, |input, cx| input.set_placeholder(tr("search"), w, cx));
                this.examples = Examples::new();
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(t.space().s4)
            .child(head.child(actions.child(language)))
            .child(div().text_base().text_color(muted).child(description))
    }
}
