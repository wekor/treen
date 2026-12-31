//! Gallery state, search and page navigation.

mod detail;
mod grid;
mod navigation;

use std::{collections::HashSet, rc::Rc};
use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::theme::{self, ThemeAppearance};
use treen::{InputEvent, InputState, SidebarItem, VirtualSidebarScrollHandle};

use crate::{catalog::Component, pages::Examples, tr};

pub(super) fn apply_gallery_theme(mode: ThemeAppearance, cx: &mut App) {
    let config = match mode {
        ThemeAppearance::Light => include_str!("../../themes/light.json"),
        ThemeAppearance::Dark => include_str!("../../themes/dark.json"),
    };
    apply_theme_config(config, cx);
}

fn apply_theme_config(config: &str, cx: &mut App) {
    if let Err(error) = theme::apply(config, cx) {
        eprintln!("Could not apply the Gallery theme: {error}");
        if !cx.has_global::<theme::Theme>() {
            theme::init(cx);
        }
    }
}

pub(super) struct Gallery {
    page: Option<Component>,
    filtered: Vec<Component>,
    search: Entity<InputState>,
    sidebar_collapsed: bool,
    expanded_width: Pixels,
    nav: VirtualSidebarScrollHandle,
    nav_items: Rc<[SidebarItem]>,
    overview: ScrollHandle,
    detail: ScrollHandle,
    code_sections: HashSet<usize>,
    pub(super) examples: Examples,
}

impl Gallery {
    pub(super) fn new(page: Option<Component>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("search")));
        cx.subscribe_in(&search, window, move |this, field, ev, window, cx| match ev {
            InputEvent::Change => {
                let query = field.read(cx).value();
                let filtered: Vec<_> = Component::ALL
                    .iter()
                    .copied()
                    .filter(|item| item.matches(&query))
                    .collect();
                if filtered != this.filtered {
                    this.nav_items = Self::nav_items(&filtered, cx);
                    this.filtered = filtered;
                }
                this.nav.scroll_to_item(0);
                this.overview.set_offset(Point::default());
                this.page = None;
                cx.notify();
            }
            InputEvent::PressEnter { .. } => {
                if let Some(item) = this.filtered.first().copied() {
                    this.open(Some(item), window, cx);
                }
            }
            _ => {}
        })
        .detach();
        let nav = VirtualSidebarScrollHandle::default();
        if let Some(item) = page {
            nav.scroll_to_item(item as usize);
        }
        Self {
            page,
            filtered: Component::ALL.to_vec(),
            search,
            sidebar_collapsed: false,
            expanded_width: treen::Sidebar::DEFAULT_WIDTH,
            nav,
            nav_items: Self::nav_items(Component::ALL, cx),
            overview: ScrollHandle::new(),
            detail: ScrollHandle::new(),
            code_sections: HashSet::from([1]),
            examples: Examples::new(),
        }
    }

    fn sidebar_width(&self, window: &Window, cx: &App) -> Pixels {
        if self.sidebar_collapsed {
            treen::Sidebar::collapsed_width(window, cx)
        } else {
            self.expanded_width
        }
    }

    fn open(&mut self, page: Option<Component>, window: &mut Window, cx: &mut Context<Self>) {
        window.blur(cx);
        self.navigate(page, cx);
    }

    // Keep keyboard focus on the destination when navigating from the sidebar.
    fn navigate(&mut self, page: Option<Component>, cx: &mut Context<Self>) {
        self.page = page;
        self.code_sections = HashSet::from([1]);
        self.detail.set_offset(Point::default());
        if let Some(ix) = self.active_index() {
            self.nav.scroll_to_item(ix);
        }
        cx.notify();
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Respect a compositor's fallback to client-side decorations.
        let caption = if matches!(window.window_decorations(), Decorations::Client { .. }) {
            treen::title_bar(px(0.), window, cx)
        } else {
            None
        };
        let top = if caption.is_some() {
            treen::TITLE_BAR_HEIGHT + px(8.)
        } else if cfg!(target_os = "macos") {
            px(38.)
        } else {
            px(24.)
        };
        let sidebar = self.sidebar(cx).pt(top).w_full();
        let content = self.content(window, cx).pt(top);
        let panes = treen::Resizable::new("catalog-layout", sidebar, content)
            .position(self.expanded_width)
            .limits(px(200.)..=px(360.))
            .min_secondary(px(500.))
            .collapsed(self.sidebar_collapsed, treen::Sidebar::collapsed_width(window, cx))
            .accessibility_label(tr("all_components"))
            .on_resize(cx.listener(|this, &width, _, cx| {
                this.expanded_width = width;
                cx.notify();
            }));
        div()
            .relative()
            .size_full()
            .flex()
            .text_sm()
            .line_height(relative(1.45))
            .child(panes)
            .children(caption)
            .when(cfg!(target_os = "macos"), |d| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top_0()
                        .h(px(30.))
                        .window_control_area(WindowControlArea::Drag),
                )
            })
    }
}

#[cfg(test)]
mod tests;
