use gpui::prelude::FluentBuilder;
use gpui::*;
use std::rc::Rc;
use treen_base::{NavigationBranch, NavigationItem, NavigationLevel};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::icon::DirectionIcons as _;
use crate::style::{BADGE_HEIGHT, focus_ring_with_color};
use crate::{ActiveTheme as _, Clickable, Icon, LayoutDirection, Sizable as _, Size, Tooltip};

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type DrawSuffix = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

// Sidebar items can outlive a frame and be shared by a virtual list. Store the
// builder, never a frame's AnyElement, and only run it on expanded rows.
#[derive(Clone, IntoElement)]
enum Suffix {
    Badge(SharedString),
    Custom(DrawSuffix),
}

impl RenderOnce for Suffix {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let slot = div()
            .min_w(BADGE_HEIGHT)
            .max_w(relative(0.5))
            .flex()
            .items_center()
            .justify_center();
        match self {
            Self::Badge(text) => slot
                .h(BADGE_HEIGHT)
                .px(t.space().s4)
                .truncate()
                .text_size(t.typography().small.text_size())
                .font_weight(FontWeight::MEDIUM)
                .child(text),
            Self::Custom(draw) => slot.max_h_full().overflow_hidden().child(draw(window, cx)),
        }
    }
}

/// A destination or expandable branch for [`super::Sidebar::item`].
///
/// Hover defaults to the sidebar accent pair. Override `sidebar-hover` and
/// `sidebar-hover-foreground` independently in the theme's `colors`.
/// With only a hover fill, the theme chooses contrasting text and icons.
#[derive(Clone)]
pub struct SidebarItem {
    destination: NavigationItem,
    label: SharedString,
    icon: Option<Icon>,
    suffix: Option<Suffix>,
    on_click: Option<OnClick>,
    pub(super) branch: Option<Box<NavigationBranch<Self>>>,
}

impl FluentBuilder for SidebarItem {}

impl AsRef<NavigationItem> for SidebarItem {
    fn as_ref(&self) -> &NavigationItem {
        &self.destination
    }
}

impl SidebarItem {
    /// Use a stable ID unique within the sidebar, including across groups and levels.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            destination: NavigationItem::new(id),
            label: label.into(),
            icon: None,
            suffix: None,
            on_click: None,
            branch: None,
        }
    }

    /// Show this icon on the rail. Items without an icon use the first grapheme of their label.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// A short trailing value, such as an unread count. Replaces any custom suffix.
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.suffix = Some(Suffix::Badge(badge.into()));
        self
    }

    /// Place a reusable element after the label and before the disclosure chevron.
    /// Replaces any badge. The icon rail hides this slot. For elements such as
    /// `div()` that cannot be cloned, use [`Self::suffix_fn`].
    ///
    /// ```
    /// use treen_ui::{Icon, IconName, SidebarItem};
    ///
    /// let item = SidebarItem::new("access", "Access")
    ///     .suffix(Icon::new(IconName::Lock))
    ///     .disabled(true);
    /// ```
    pub fn suffix(self, element: impl IntoElement + Clone + 'static) -> Self {
        self.suffix_fn(move |_, _| element.clone())
    }

    /// Build any trailing element when the row renders, including in a virtual list.
    /// Hidden rows and the icon rail skip the builder.
    ///
    /// ```
    /// use gpui::{Styled, div, px};
    /// use treen_theme::ActiveTheme as _;
    /// use treen_ui::SidebarItem;
    ///
    /// let item = SidebarItem::new("inbox", "Inbox")
    ///     .suffix_fn(|_, cx| div().size(px(6.)).rounded_full().bg(cx.theme().destructive));
    /// ```
    pub fn suffix_fn<E: IntoElement>(mut self, draw: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        self.suffix = Some(Suffix::Custom(Rc::new(move |w, cx| draw(w, cx).into_any_element())));
        self
    }

    /// Mark the current page independently of keyboard focus.
    pub fn active(mut self, active: bool) -> Self {
        self.destination.active = active;
        self
    }

    /// Block pointer and keyboard activation and skip the item during traversal.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.destination.disabled = disabled;
        self
    }

    /// Append one child. A branch without a click handler toggles on row activation.
    pub fn child(self, item: Self) -> Self {
        self.children([item])
    }

    /// Append children in display order. Children can have their own children.
    pub fn children(mut self, items: impl IntoIterator<Item = Self>) -> Self {
        self.branch.get_or_insert_default().children.extend(items);
        self
    }

    /// Start a branch open or closed (default). Later renders keep the user's choice by ID.
    pub fn default_expanded(mut self, expanded: bool) -> Self {
        self.branch.get_or_insert_default().default_expanded = expanded;
        self
    }

    /// Control expansion from the host. Use [`Self::on_expanded_change`] to accept requests.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.branch.get_or_insert_default().expanded = Some(expanded);
        self
    }

    /// Receive the proposed expansion state. Programmatic changes are silent.
    pub fn on_expanded_change(mut self, change: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.branch.get_or_insert_default().on_change = Some(Rc::new(change));
        self
    }

    /// Handle activation by pointer, keyboard or assistive technology. On branches
    /// with a handler, the chevron toggles the children independently of this action.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Render a standalone shortcut with its own Tab stop, without its children.
    pub fn into_button(self, collapsed: bool, cx: &App) -> Clickable {
        self.row(collapsed, &NavigationLevel::default(), false, cx)
    }

    pub(super) fn row(self, collapsed: bool, level: &NavigationLevel, guides: bool, cx: &App) -> Clickable {
        let t = cx.theme();
        let current = self.destination.active;
        let active = current || level.hidden_active;
        let disabled = self.destination.disabled;
        let separate = self.on_click.is_some();
        let (accent, accent_fg) = (t.sidebar_accent, t.sidebar_accent_foreground);
        let ring = focus_ring_with_color(t, t.sidebar_ring);
        let height = Size::Medium.control_height(t);
        let control = if !collapsed && matches!(self.suffix, Some(Suffix::Custom(_))) {
            self.destination.container()
        } else {
            self.destination.control()
        };
        let mut button = control
            .accessibility_label(self.label.clone())
            .w_full()
            .h(height)
            .flex_none()
            .flex()
            .items_center()
            .rounded(t.radius().r8)
            .overflow_hidden()
            .text_sm()
            .text_color(if active { accent_fg } else { t.sidebar_foreground })
            .focus_visible(move |s| s.shadow(ring))
            .when(active, |b| b.bg(accent).font_weight(FontWeight::MEDIUM))
            .when(current, |b| {
                b.a11y_synthetic_children(|tree| tree.parent_node().set_aria_current(accesskit::AriaCurrent::Page))
            })
            .when(disabled, |b| b.opacity(t.tokens().disabled_opacity).cursor_default())
            .when(!disabled, |b| b.cursor_pointer())
            .when(!disabled && !active, |b| {
                let hover = t.color("sidebar-hover").unwrap_or(accent);
                let hover_fg = t.color("sidebar-hover-foreground").unwrap_or(accent_fg);
                b.hover(|s| s.bg(hover).text_color(hover_fg))
                    .active(|s| s.bg(accent).text_color(accent_fg))
            })
            .when_some(self.on_click, |b, click| {
                b.on_click(move |event, window, cx| click(event, window, cx))
            });
        if let Some(Suffix::Badge(badge)) = &self.suffix {
            button = button.aria_description(badge.clone());
        }
        let direction = LayoutDirection::global(cx);
        let rtl = direction.is_rtl();
        if !collapsed && level.depth > 0 {
            button = button.child(indentation(level.depth, guides, rtl, cx));
        }
        if let Some(icon) = self.icon {
            button = button.child(icon.with_size(Size::Medium));
        } else if collapsed && let Some(initial) = self.label.graphemes(true).next() {
            button = button.child(initial.to_owned());
        }
        if collapsed {
            return button
                .max_w(height)
                .mx_auto()
                .justify_center()
                .tooltip_with_key(self.label.clone(), move |w, cx| {
                    Tooltip::new(self.label.clone()).build(w, cx)
                });
        }
        button = button
            .gap(t.space().s8)
            .px(t.space().s8)
            .when(rtl, |b| b.flex_row_reverse().text_align(direction.text_align()))
            .child(div().flex_1().min_w_0().truncate().child(self.label))
            .when_some(self.suffix, |b, suffix| {
                b.when(rtl, |b| b.pl(t.space().s4))
                    .when(!rtl, |b| b.pr(t.space().s4))
                    .child(suffix)
            });
        if let Some(open) = level.expanded {
            let caret = div()
                .id("disclosure")
                .size(Size::Small.control_height(t))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(t.radius().r6)
                .child(Icon::new(direction.disclosure(open)).with_size(Size::Small));
            if separate {
                button = button.child(level.disclosure(caret));
            } else {
                button = level.toggle_on_click(button).child(caret);
            }
        }
        button
    }
}

// Leave room for labels and chevrons in narrow panels, even on deep paths.
fn indentation(depth: usize, guides: bool, rtl: bool, cx: &App) -> Div {
    let t = cx.theme();
    let step = t.space().s16;
    let gap = t.space().s8;
    let color = t.sidebar_border;
    div()
        .h_full()
        .flex_none()
        .w(step * depth as f32)
        .max_w(relative(0.4))
        // Cancel the row gap so one indentation step always occupies exactly one column.
        .when(rtl, |d| d.ml(-gap))
        .when(!rtl, |d| d.mr(-gap))
        .when(guides && step > px(0.), |gutter| {
            gutter.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        for i in 0..depth {
                            let offset = step * (i as f32 + 0.5);
                            if offset > bounds.size.width {
                                break;
                            }
                            let x = if rtl {
                                bounds.right() - offset
                            } else {
                                bounds.left() + offset
                            };
                            let line = Bounds::new(point(x, bounds.top()), size(px(1.), bounds.size.height));
                            window.paint_quad(fill(line, color));
                        }
                    },
                )
                .size_full(),
            )
        })
}
