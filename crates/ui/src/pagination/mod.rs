//! Controlled page navigation. The owner receives page requests and supplies the current page.
//! Each gap offers up to 100 hidden pages nearest the current page.

use crate::ActiveTheme as _;
use crate::icon::DirectionIcons as _;
use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::{PageItem, Pagination as Pages};

use crate::menu::{DropdownMenu as _, PopupMenuItem};
use crate::style::COMPACT_MENU_HEIGHT;
use crate::{Button, ButtonVariants as _, Icon, IconName, Sizable as _, Size, tr};

/// Limit each menu to the hidden pages nearest the current page.
const MENU_PAGES: usize = 100;

type OnPageChange = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// One-based page navigation with an outlined current page.
#[derive(IntoElement)]
#[must_use]
pub struct Pagination {
    id: ElementId,
    current: usize,
    total: usize,
    on_page_change: Option<OnPageChange>,
}

impl Pagination {
    /// Create a pager on the first page with no adjacent pages.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            current: 1,
            total: 1,
            on_page_change: None,
        }
    }

    /// Mark this page as current, clamped to the available range at render time.
    pub fn current_page(mut self, page: usize) -> Self {
        self.current = page;
        self
    }

    /// Set the page count. Zero leaves both navigation buttons disabled.
    pub fn total_pages(mut self, pages: usize) -> Self {
        self.total = pages;
        self
    }

    /// Request another one-based page. Re-rendering or selecting the current page is silent.
    pub fn on_page_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_page_change = Some(Rc::new(f));
        self
    }
}

/// Return the part of a gap shown in its menu.
fn menu_pages(hidden: std::ops::Range<usize>, current: usize) -> std::ops::Range<usize> {
    if hidden.len() <= MENU_PAGES {
        return hidden;
    }
    if current < hidden.start {
        hidden.start..hidden.start + MENU_PAGES
    } else {
        hidden.end - MENU_PAGES..hidden.end
    }
}

impl RenderOnce for Pagination {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = crate::LayoutDirection::global(cx).is_rtl();
        let theme = cx.theme();
        let square = Size::Medium.control_height(theme);
        let icon_padding = theme.space().s6;
        let state = Pages::new(self.current, self.total);
        let current = state.current_page();
        let go = |page: Option<usize>, button: Button| {
            let Some(page) = page else { return button.disabled(true) };
            let Some(change) = self.on_page_change.clone() else {
                return button;
            };
            button.on_click(move |_, window, cx| change(&page, window, cx))
        };
        let previous = go(
            state.previous_page(),
            Button::new("previous")
                .ghost()
                .map(|b| {
                    if rtl {
                        b.pr(icon_padding).flex_row_reverse().icon(IconName::ChevronRight)
                    } else {
                        b.pl(icon_padding).icon(IconName::ChevronLeft)
                    }
                })
                .label(tr("common.previous")),
        );
        let next = go(
            state.next_page(),
            Button::new("next")
                .ghost()
                .map(|b| {
                    if rtl {
                        b.pl(icon_padding).flex_row_reverse()
                    } else {
                        b.pr(icon_padding)
                    }
                })
                .label(tr("common.next"))
                .child(Icon::new(crate::LayoutDirection::global(cx).forward()).with_size(Size::Medium)),
        );
        let items = state.items().map(|item| match item {
            PageItem::Page(page) if page == current => Button::new(("page", page))
                .outline()
                .a11y_synthetic_children(|tree| tree.parent_node().set_aria_current(accesskit::AriaCurrent::Page))
                .min_w(square)
                .px(theme.space().s8)
                .label(page.to_string())
                .into_any_element(),
            PageItem::Page(page) => go(
                Some(page),
                Button::new(("page", page))
                    .ghost()
                    .min_w(square)
                    .px(theme.space().s8)
                    .label(page.to_string()),
            )
            .into_any_element(),
            PageItem::Ellipsis(hidden) => {
                let change = self.on_page_change.clone();
                // The start identifies the trigger. A new end invalidates its open menu.
                let end = hidden.end;
                Button::new(("more", hidden.start))
                    .ghost()
                    .icon(IconName::Ellipsis)
                    .accessibility_label(tr("common.more_pages"))
                    .dropdown_menu(move |mut menu, _, _| {
                        for page in menu_pages(hidden.clone(), current) {
                            let change = change.clone();
                            menu = menu.item(PopupMenuItem::new(page.to_string()).on_click(move |_, window, cx| {
                                if let Some(change) = &change {
                                    change(&page, window, cx)
                                }
                            }));
                        }
                        menu.min_width(px(56.)).max_height(COMPACT_MENU_HEIGHT)
                    })
                    .menu_revision(end)
                    .into_any_element()
            }
        });
        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(tr("common.pages"))
            .flex()
            .items_center()
            .gap(theme.space().s2)
            .when(rtl, |row| row.flex_row_reverse())
            .child(previous)
            .children(items)
            .child(next)
    }
}

#[cfg(test)]
mod tests {
    use super::{Pagination, menu_pages};
    use crate::tests::{accessibility_nodes, press, themed_app};
    use gpui::{Context, IntoElement, Render, VisualTestContext, Window};

    #[test]
    fn a_short_gap_lists_every_page_and_a_long_one_those_nearest() {
        assert_eq!(menu_pages(2..8, 1), 2..8);
        assert_eq!(menu_pages(4..10_000, 1), 4..104);
        assert_eq!(menu_pages(2..9_997, 10_000), 9_897..9_997);
    }

    struct Results {
        current: usize,
        pages: usize,
        requests: Vec<usize>,
    }

    impl Render for Results {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Pagination::new("results")
                .current_page(self.current)
                .total_pages(self.pages)
                .on_page_change(cx.listener(|s, &page, _, _| s.requests.push(page)))
        }
    }

    fn open_gap_at_last_item(cx: &mut VisualTestContext, tab_stop: usize) {
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.blur(cx);
            for _ in 0..tab_stop {
                w.focus_next(cx);
            }
        });
        press(cx, "up");
    }

    #[test]
    fn shrinking_the_page_count_cannot_commit_a_page_from_the_old_menu() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Results {
            current: 1,
            pages: 12,
            requests: Vec::new(),
        });
        cx.simulate_accessibility_activation();
        // The previous button is disabled. The gap follows pages 1, 2 and 3.
        open_gap_at_last_item(cx, 4);
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            assert!(
                nodes
                    .values()
                    .any(|n| n["aria"]["role"] == "MenuItem" && n["aria"]["label"] == "11")
            );
            view.update(cx, |s, cx| {
                s.pages = 8;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(!accessibility_nodes(w).values().any(|n| n["aria"]["role"] == "MenuItem"));
            assert!(view.read(cx).requests.is_empty());
        });
        // Enter must reopen the focused gap, not submit the previously highlighted page.
        press(cx, "enter");
        cx.update(|_, cx| assert!(view.read(cx).requests.is_empty()));
        press(cx, "end");
        press(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).requests, [7]));
    }

    #[test]
    fn the_two_gaps_offer_different_pages() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Results {
            current: 6,
            pages: 12,
            requests: Vec::new(),
        });
        // Previous, 1, gap, 5, 6, 7, gap, 12, Next.
        for stop in [3, 7] {
            open_gap_at_last_item(cx, stop);
            press(cx, "enter");
        }
        cx.update(|_, cx| assert_eq!(view.read(cx).requests, [4, 11]));
    }
}
