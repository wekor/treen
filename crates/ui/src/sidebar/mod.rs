//! A collapsible sidebar with a scrollable body and fixed header and footer.
//! The host owns the current page, filtering and collapse state.

mod item;
mod layout;

pub use item::SidebarItem;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use treen_base::{NavigationRow as Row, NavigationTree, navigation_list, scroll_bounce, virtual_navigation_view};

use crate::style::{SectionStyle, refine_section};
use crate::{ActiveTheme as _, Button, ButtonVariants as _, IconName, Sizable as _, Size, tr};
use layout::Layout;

enum Content {
    Heading(SharedString),
    Custom(AnyElement),
}

/// The mixed content of an ordinary sidebar.
#[derive(Default)]
pub struct SidebarRows {
    scroll: Option<ScrollHandle>,
    indent_guides: bool,
    group_style: SectionStyle,
    groups: Vec<layout::Group>,
    children: Vec<Row<SidebarItem, Content>>,
}

/// A flat list of shared destinations.
pub struct VirtualRows {
    items: Rc<[SidebarItem]>,
    active: Option<usize>,
    scroll: Option<VirtualSidebarScrollHandle>,
}

/// Scroll a virtual sidebar independently of the current page and keyboard focus.
/// Keep one handle per sidebar and attach it with [`VirtualSidebar::track_scroll`].
#[derive(Clone, Default)]
pub struct VirtualSidebarScrollHandle(Rc<VirtualScroll>);

#[derive(Default)]
struct VirtualScroll {
    list: RefCell<Option<ListState>>,
    reveal: Cell<Option<usize>>,
}

impl VirtualSidebarScrollHandle {
    /// Reveal a zero-based row on the next render. Invalid indices are ignored.
    pub fn scroll_to_item(&self, index: usize) {
        self.0.reveal.set(Some(index));
    }

    /// The GPUI list from the most recent render.
    pub fn list_state(&self) -> Option<ListState> {
        self.0.list.borrow().clone()
    }

    fn bind(&self, list: &ListState, viewport: &treen_base::VirtualList) {
        self.0.list.replace(Some(list.clone()));
        if let Some(index) = self.0.reveal.take() {
            viewport.reveal(index);
        }
    }
}

/// A sidebar that builds only the visible buttons and the focused button.
pub type VirtualSidebar = Sidebar<VirtualRows>;

/// A scrollable column with a fixed header and footer.
///
/// Use [`Self::item`] for keyboard navigation and [`ParentElement::child`] for
/// arbitrary GPUI elements. Up, Down, Home and End move focus between enabled
/// destinations. Enter and Space activate the focused item. Right opens a branch
/// or enters its first enabled child. Left closes it or returns to its parent.
/// For a large flat list use [`Sidebar::virtualized`] with a persistent snapshot.
///
/// ```
/// use treen_ui::{IconName, Sidebar, SidebarItem};
///
/// let sidebar = Sidebar::new("workspace")
///     .header("Workspace")
///     .group("Project", [
///         SidebarItem::new("files", "Files").icon(IconName::Folder)
///             .default_expanded(true)
///             .child(SidebarItem::new("drafts", "Drafts").active(true)),
///         SidebarItem::new("settings", "Settings").icon(IconName::Settings),
///     ]);
/// ```
#[must_use]
pub struct Sidebar<B = SidebarRows> {
    id: ElementId,
    label: Option<SharedString>,
    collapsed: bool,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
    header_style: SectionStyle,
    content_style: SectionStyle,
    footer_style: SectionStyle,
    body: B,
    style: StyleRefinement,
}

impl Sidebar {
    /// Default width of an expanded sidebar, including padding.
    pub const DEFAULT_WIDTH: Pixels = px(256.);

    /// Default width of an icon rail, including padding.
    pub const COLLAPSED_WIDTH: Pixels = px(48.);

    /// Width required by the default rail, including the current icon size and both insets.
    pub fn collapsed_width(window: &Window, cx: &App) -> Pixels {
        let theme = cx.theme();
        let icon = theme.icon().i16.to_pixels(window.rem_size());
        Self::COLLAPSED_WIDTH.max(icon + theme.space().s8 * 2.)
    }

    /// Create a sidebar whose scroll position and navigation focus are scoped to this ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self::with_body(id, SidebarRows::default())
    }

    /// Use a shared snapshot for a large, flat list. Keep it in your view and
    /// replace it when the data changes. GPUI builds only the visible buttons
    /// and, after manual scrolling, the focused button. Each entry is one
    /// shortcut. Use [`Sidebar::new`] for nested destinations.
    ///
    /// ```
    /// use treen_ui::{Sidebar, SidebarItem};
    /// use std::rc::Rc;
    ///
    /// let pages: Rc<[SidebarItem]> = (0..500)
    ///     .map(|i: usize| SidebarItem::new(i, format!("Page {i}")))
    ///     .collect();
    /// let sidebar = Sidebar::virtualized("pages", pages.clone()).active_index(3).header("Pages");
    /// ```
    pub fn virtualized(id: impl Into<ElementId>, items: Rc<[SidebarItem]>) -> VirtualSidebar {
        Sidebar::with_body(
            id,
            VirtualRows {
                items,
                active: None,
                scroll: None,
            },
        )
    }

    /// A localized toggle for a left sidebar. Use its click handler to change
    /// the same host-owned value passed to [`Self::collapsed`].
    pub fn toggle_button(id: impl Into<ElementId>, collapsed: bool) -> Button {
        let label = tr(if collapsed {
            "sidebar.expand"
        } else {
            "sidebar.collapse"
        });
        Button::new(id)
            .ghost()
            .small()
            .icon(IconName::PanelLeft)
            .aria_expanded(!collapsed)
            .accessibility_label(label)
            .tooltip(label)
    }

    /// Supply a scroll handle to reveal items from the host. Indices count
    /// visible destinations in preorder, group headings and custom children.
    pub fn track_scroll(mut self, scroll: &ScrollHandle) -> Self {
        self.body.scroll = Some(scroll.clone());
        self
    }

    /// Show vertical guides along nested rows. Off by default.
    pub fn indent_guides(mut self, show: bool) -> Self {
        self.body.indent_guides = show;
        self
    }

    /// Append a keyboard-navigable destination.
    pub fn item(mut self, item: SidebarItem) -> Self {
        self.body.children.push(Row::Item(item));
        self
    }

    /// Append destinations in display order.
    pub fn items(mut self, items: impl IntoIterator<Item = SidebarItem>) -> Self {
        self.body.children.extend(items.into_iter().map(Row::Item));
        self
    }

    /// Append a section heading and its destinations. On the rail, the heading
    /// is visually hidden but keeps its accessible name and scroll index.
    pub fn group(self, label: impl Into<SharedString>, items: impl IntoIterator<Item = SidebarItem>) -> Self {
        self.push_group(label.into(), items, None)
    }

    fn push_group(
        mut self,
        label: SharedString,
        items: impl IntoIterator<Item = SidebarItem>,
        style: SectionStyle,
    ) -> Self {
        let start = self.body.children.len();
        self.body.children.push(Row::Other(Content::Heading(label)));
        self = self.items(items);
        self.body.groups.push(layout::Group {
            rows: start..self.body.children.len(),
            style,
        });
        self
    }

    /// Style all groups, including their headings and expanded descendants.
    /// Groups default to the theme's small padding on all sides.
    pub fn group_style(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        refine_section(&mut self.body.group_style, style);
        self
    }

    /// Add a group with its own overrides on top of [`Self::group_style`].
    pub fn group_with_style(
        self,
        label: impl Into<SharedString>,
        items: impl IntoIterator<Item = SidebarItem>,
        style: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.push_group(label.into(), items, Some(Box::new(style(StyleRefinement::default()))))
    }
}

impl VirtualSidebar {
    /// Connect a persistent scroll handle to the virtual list.
    pub fn track_scroll(mut self, scroll: &VirtualSidebarScrollHandle) -> Self {
        self.body.scroll = Some(scroll.clone());
        self
    }

    /// Set the current page without rebuilding the snapshot. Overrides the
    /// items' active flags. An out-of-range index leaves no current page.
    pub fn active_index(mut self, index: usize) -> Self {
        self.body.active = Some(index);
        self
    }
}

impl<B> Sidebar<B> {
    fn with_body(id: impl Into<ElementId>, body: B) -> Self {
        Self {
            id: id.into(),
            label: None,
            collapsed: false,
            header: None,
            footer: None,
            header_style: None,
            content_style: None,
            footer_style: None,
            body,
            style: StyleRefinement::default(),
        }
    }

    /// Name this navigation landmark for assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Collapse to top-level icons with tooltips, preserving branch expansion.
    /// An explicit width overrides the default in either state. The host controls
    /// custom children and slots.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Pin arbitrary content above the scrollable body.
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// Override the fixed header's style. The default padding is `space.s8`.
    pub fn header_style(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        refine_section(&mut self.header_style, style);
        self
    }

    /// Style the scrollable content independently of the header, groups and footer.
    /// The content has no padding by default.
    pub fn content_style(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        refine_section(&mut self.content_style, style);
        self
    }

    /// Pin arbitrary content below the scrollable body.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Override the fixed footer's style. The default padding is `space.s8`.
    pub fn footer_style(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        refine_section(&mut self.footer_style, style);
        self
    }
}

impl ParentElement for Sidebar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body
            .children
            .extend(elements.into_iter().map(|el| Row::Other(Content::Custom(el))));
    }
}

impl<B> Styled for Sidebar<B> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

trait Body: 'static {
    fn render(self, id: &ElementId, layout: &Layout, window: &mut Window, cx: &mut App) -> Div;
}

impl Body for SidebarRows {
    fn render(self, id: &ElementId, layout: &Layout, window: &mut Window, cx: &mut App) -> Div {
        let scroll = self.scroll.unwrap_or_else(|| {
            window
                .use_keyed_state((id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone()
        });
        let content_id = (id.clone(), "content").into();
        let heading_changed = !self.groups.is_empty() && layout.heading_changed(id, window);
        let other = |index, content, focused, cx: &App| match content {
            Content::Custom(element) => element,
            Content::Heading(label) => {
                if heading_changed
                    && let Some(focused) = focused
                    && focused > index
                {
                    scroll.scroll_to_item(focused);
                }
                layout.heading(label, index, cx).into_any_element()
            }
        };
        let nested = self
            .children
            .iter()
            .any(|row| matches!(row, Row::Item(item) if item.branch.as_ref().is_some_and(|b| !b.children.is_empty())));
        let body = if nested || !self.groups.is_empty() {
            let navigation = NavigationTree {
                rows: self.children,
                roots_only: layout.rail,
                take_branch: |item| item.branch.take(),
            }
            .render(
                content_id,
                &scroll,
                window,
                cx,
                |item, level, cx| item.row(layout.rail, level, self.indent_guides, cx),
                other,
            );
            layout.groups(navigation, self.groups, self.group_style)
        } else {
            navigation_list(
                content_id,
                &scroll,
                self.children,
                window,
                cx,
                |item, cx| item.into_button(layout.rail, cx),
                other,
            )
        }
        .size_full()
        .overflow_y_scroll()
        .restrict_scroll_to_axis();
        layout.body(scroll_bounce((id.clone(), "bounce"), &scroll, body), &scroll)
    }
}

impl Body for VirtualRows {
    fn render(self, id: &ElementId, layout: &Layout, window: &mut Window, cx: &mut App) -> Div {
        let rail = layout.rail;
        let (body, scroll, viewport) = virtual_navigation_view(
            (id.clone(), "content").into(),
            self.items,
            self.active,
            Size::Medium.control_height(cx.theme()),
            window,
            cx,
            move |item, active, cx| item.clone().active(active).into_button(rail, cx),
        );
        if let Some(handle) = self.scroll {
            handle.bind(&scroll, &viewport);
        }
        layout.body(body.size_full(), &scroll)
    }
}

impl<B: Body> IntoElement for Sidebar<B> {
    type Element = ViewElement<Self>;

    #[track_caller]
    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl<B: Body> RenderOnce for Sidebar<B> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let layout = Layout::new(&self, window, cx);
        let body = self
            .body
            .render(&self.id, &layout, window, cx)
            .when_some(self.content_style, |d, style| d.map(crate::overrides(&style)));
        div()
            .id(treen_base::input::TextSelection::scope_id(self.id))
            .role(Role::Navigation)
            .when_some(self.label, |d, label| d.aria_label(label))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(layout.width)
            .h_full()
            .overflow_hidden()
            .bg(cx.theme().sidebar)
            .text_color(cx.theme().sidebar_foreground)
            .map(crate::overrides(&self.style))
            .when_some(self.header, |d, header| {
                d.child(layout.slot(self.header_style).child(header))
            })
            .child(body)
            .when_some(self.footer, |d, footer| {
                d.child(layout.slot(self.footer_style).child(footer))
            })
    }
}

#[cfg(test)]
mod tests;
