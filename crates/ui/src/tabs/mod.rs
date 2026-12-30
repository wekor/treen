//! Tabs with optional content. Treen Base owns selection, keyboard traversal and accessible state.
//!
//! Horizontal tabs use content widths and scroll when constrained. Set an explicit
//! width (including `w_full()`) to share it equally across the tabs.

mod indicator;
mod variant;

use indicator::Indicator;
use std::rc::Rc;
pub use variant::TabVariant;

use crate::{ActiveTheme as _, Icon, Sizable, Size};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::{TabList, TabListParts, TabSelection};

type RenderPanel = Box<dyn FnOnce(usize, &mut Window, &mut App) -> AnyElement>;

/// A horizontal or vertical list of tabs with an optional active panel.
///
/// ```
/// use treen_ui::TabBar;
///
/// let tabs = TabBar::new("settings")
///     .children(["General", "Security"])
///     .panel(|index, _, _| ["General settings", "Security settings"][index]);
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct TabBar {
    list: TabList,
    tabs: Vec<Tab>,
    label: Option<SharedString>,
    panel: Option<RenderPanel>,
    variant: TabVariant,
    size: Size,
    style: StyleRefinement,
}

impl TabBar {
    /// Create a tab bar with a stable interaction ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            list: TabList::new(id.into()),
            tabs: Vec::new(),
            label: None,
            panel: None,
            variant: TabVariant::default(),
            size: Size::Medium,
            style: StyleRefinement::default(),
        }
    }

    /// Set the appearance of the entire bar. Defaults to [`TabVariant::Segmented`].
    pub fn with_variant(mut self, variant: TabVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Arrange tabs in a row (default) or a column. Arrow keys follow the axis.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.list.axis = axis;
        self
    }

    /// Name this group for assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Activate on keyboard navigation. By default Enter or Space confirms a move.
    pub fn activate_on_focus(mut self, activate: bool) -> Self {
        self.list.activate_on_focus = activate;
        self
    }

    /// Wrap arrow navigation at either end. Enabled by default.
    pub fn loop_focus(mut self, enabled: bool) -> Self {
        self.list.loop_focus = enabled;
        self
    }

    /// Append a label or a configured tab.
    pub fn child(mut self, tab: impl Into<Tab>) -> Self {
        self.tabs.push(tab.into());
        self
    }

    /// Append labels or configured tabs in display order.
    pub fn children(mut self, tabs: impl IntoIterator<Item = impl Into<Tab>>) -> Self {
        self.tabs.extend(tabs.into_iter().map(Into::into));
        self
    }

    /// Select a tab by its zero-based index.
    pub fn selected_index(mut self, ix: usize) -> Self {
        self.list.selection = Some(TabSelection::Index(ix));
        self
    }

    /// Select a tab by its stable ID, even if it is added later in this builder.
    /// A missing ID leaves the bar unselected.
    pub fn selected_id(mut self, id: impl Into<ElementId>) -> Self {
        self.list.selection = Some(TabSelection::Id(id.into()));
        self
    }

    /// Keep selection locally while mounted. Start at this index or the first enabled tab.
    /// Use `selected_index` or `selected_id` instead to control selection externally.
    pub fn default_selected_index(mut self, index: usize) -> Self {
        self.list.selection = Some(TabSelection::Default(index));
        self
    }

    /// Render only the active tab's content, below a row or beside a column.
    /// With no explicit selection the first enabled tab is selected locally.
    /// Keep persistent panel state in the host when switching tabs.
    pub fn panel<E: IntoElement>(mut self, render: impl FnOnce(usize, &mut Window, &mut App) -> E + 'static) -> Self {
        self.list.selection.get_or_insert(TabSelection::Default(0));
        self.panel = Some(Box::new(move |index, window, cx| {
            render(index, window, cx).into_any_element()
        }));
        self
    }

    /// Receive the zero-based tab index on activation, including explicit reselection.
    pub fn on_select(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.list.on_select = Some(Rc::new(f));
        self
    }
}

impl Sizable for TabBar {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for TabBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A tab with an optional leading icon, label, count and trailing content.
#[derive(Default)]
pub struct Tab {
    id: Option<ElementId>,
    label: Option<SharedString>,
    icon: Option<AnyElement>,
    accessibility_label: Option<SharedString>,
    count: Option<usize>,
    children: Vec<AnyElement>,
    disabled: bool,
}

impl<T: Into<SharedString>> From<T> for Tab {
    fn from(label: T) -> Self {
        Self::new().label(label)
    }
}

impl Tab {
    /// Create an empty tab.
    pub fn new() -> Self {
        Self::default()
    }

    /// Keep focus and child state with this tab when it moves. Use a unique
    /// key within the bar. Tabs without a key use their display index.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Show a leading icon. Give icon-only tabs an accessibility label.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into().into_any_element());
        self
    }

    /// Set an accessible name in place of the visible label. Counts are still announced.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Set the tab's text label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Show a count after the label. Pass `None` while the count is unknown.
    ///
    /// Counts do not change the bar's layout policy or reserve digit slots.
    /// Assistive technology reads the full count even when space is limited.
    pub fn count(mut self, count: impl Into<Option<usize>>) -> Self {
        self.count = count.into();
        self
    }

    /// Prevent activation of this tab.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl ParentElement for Tab {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Tab {
    fn name(&self) -> Option<&SharedString> {
        self.accessibility_label.as_ref().or(self.label.as_ref())
    }

    fn content(self, mut control: treen_base::Pressable, layout: &TabLayout, picked: bool) -> treen_base::Pressable {
        let count = self.count.map(|n| SharedString::new(itoa::Buffer::new().format(n)));
        if layout.accessible {
            control = match (self.name(), &count) {
                (Some(label), Some(count)) => control.accessibility_label(format!("{label}, {count}")),
                (Some(label), None) => control.accessibility_label(label.clone()),
                (None, Some(count)) => control.accessibility_label(count.clone()),
                (None, None) => control,
            };
        }
        let control = control.children(self.icon);
        let number = count.map(|text| {
            div()
                .flex_none()
                .when(layout.equal, |d| {
                    d.min_w_0()
                        .max_w(if self.label.is_some() {
                            relative(0.5)
                        } else {
                            relative(1.)
                        })
                        .text_ellipsis()
                })
                .text_xs()
                .text_color(layout.variant.count_color(picked, &layout.theme))
                .child(text)
        });
        if !layout.equal || self.label.is_none() && number.is_none() {
            return control.children(self.label).children(number).children(self.children);
        }

        let label = self.label.map(|text| div().min_w_0().text_ellipsis().child(text));
        if self.children.is_empty() {
            return control.children(label).children(number);
        }

        // In a fixed-width tab the trailing control stays put while counts load.
        let group = div()
            .flex()
            .flex_1()
            .min_w_0()
            .when(layout.rtl, |d| d.flex_row_reverse())
            .items_center()
            .justify_center()
            .gap(layout.theme.space().s4)
            .children(label)
            .children(number);
        control.child(group).children(self.children)
    }
}

struct TabLayout {
    theme: treen_theme::Theme,
    variant: TabVariant,
    accessible: bool,
    rtl: bool,
    equal: bool,
    vertical: bool,
}

#[derive(Default)]
struct TabScroll {
    handle: ScrollHandle,
    target: Option<usize>,
    focused: bool,
}

impl TabScroll {
    fn track(
        list: Stateful<Div>,
        id: &ElementId,
        axis: Axis,
        target: Option<usize>,
        focused: bool,
        window: &mut Window,
    ) -> Stateful<Div> {
        let handle = window.with_global_id(id.clone(), |id, window| {
            window.with_element_state(id, |previous: Option<Self>, _| {
                let mut scroll = previous.unwrap_or_default();
                // Resizing and late counts must not override the user's scroll position.
                if let Some(index) = target
                    && (target != scroll.target || (focused && !scroll.focused))
                {
                    scroll.handle.scroll_to_item(index);
                }
                scroll.target = target;
                scroll.focused = focused;
                (scroll.handle.clone(), scroll)
            })
        });
        match axis {
            Axis::Horizontal => list.overflow_x_scroll(),
            Axis::Vertical => list.overflow_y_scroll(),
        }
        .restrict_scroll_to_axis()
        .track_scroll(&handle)
    }
}

impl RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let len = self.tabs.len();
        let axis = self.list.axis;
        let vertical = axis == Axis::Vertical;
        let id = self.list.id.clone();
        let TabListParts {
            mut list,
            selected,
            focused,
            tabs: controls,
        } = self
            .list
            .build(&self.tabs, |tab| tab.id.as_ref(), |tab| tab.disabled, window, cx);
        let has_panel = self.panel.is_some();
        let panel = self.panel.zip(selected).map(|(render, index)| {
            let tab = &self.tabs[index];
            let key = tab.id.clone().unwrap_or_else(|| index.into());
            let halo = crate::halo(cx);
            treen_base::tab_panel((key, "panel").into(), tab.name().cloned())
                .min_w_0()
                .rounded(cx.theme().radius().r8)
                .focus_visible(move |s| s.shadow(halo))
                .when(vertical, |d| d.flex_1())
                .when(!vertical, |d| d.w_full())
                .child(Panel { render, index })
        });
        let layout = TabLayout {
            theme: cx.theme().clone(),
            variant: self.variant,
            accessible: window.is_a11y_active(),
            rtl: crate::LayoutDirection::global(cx).is_rtl(),
            vertical,
            equal: !vertical && matches!(self.style.size.width, Some(Length::Definite(_))),
        };
        let theme = &layout.theme;
        let text = theme.foreground;
        let ring = theme.ring;
        let padding = if layout.equal {
            theme.space().s2
        } else {
            theme.space().s6
        };
        let (highlight, mut target) = selected.and_then(|_| Indicator::pair(&layout)).unzip();
        let leading = usize::from(highlight.is_some());
        let tabs = self
            .tabs
            .into_iter()
            .zip(controls)
            .enumerate()
            .map(|(ix, (tab, control))| {
                let picked = selected == Some(ix);
                let position = if layout.rtl && !vertical { len - ix - 1 } else { ix };
                let control = layout
                    .tab(control, picked, position == 0, position + 1 == len)
                    .flex()
                    .map(|tab| {
                        if vertical {
                            tab.flex_none()
                                .h(self.size.control_height(theme))
                                .min_w_0()
                                .overflow_hidden()
                        } else if layout.equal {
                            tab.flex_1().min_w_0().overflow_hidden()
                        } else {
                            tab.flex_none()
                        }
                    })
                    .when(layout.rtl, |t| t.flex_row_reverse())
                    .items_center()
                    .gap(theme.space().s4)
                    .when(!vertical, |t| t.h_full().justify_center())
                    .px(padding)
                    .line_height(relative(1.))
                    .text_size(self.size.control_text_size(theme))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .when(!tab.disabled && !picked, |t| {
                        t.cursor_pointer().hover(move |s| s.text_color(text))
                    })
                    .focus_visible(move |s| s.border_color(ring))
                    .when(picked, |t| t.children(target.take()))
                    .when(tab.disabled, |t| t.opacity(theme.tokens().disabled_opacity));
                tab.content(control, &layout, picked)
            });
        list = layout
            .bar(list, self.size)
            .when_some(self.label, |list, name| list.aria_label(name))
            .relative()
            .flex()
            .min_w_0()
            // Use the physical left edge as the scroll origin even in reverse order.
            .when(!vertical && layout.rtl, |list| list.flex_row_reverse().justify_start())
            .when(!vertical, |list| list.items_center().h(self.size.control_height(theme)))
            .when(vertical, |list| list.flex_col().min_h_0())
            .children(highlight)
            .children(tabs);
        if !layout.equal {
            let reveal = focused.or(selected).map(|ix| leading + ix);
            list = TabScroll::track(list, &id, axis, reveal, focused.is_some(), window);
        }
        list.style().refine(&self.style);
        if !has_panel {
            return list.into_any_element();
        }
        div()
            .id(id)
            .flex()
            .items_start()
            .w_full()
            .min_w_0()
            .min_h_0()
            .gap(theme.space().s8)
            .when(!vertical, |d| d.flex_col().when(layout.rtl, |d| d.items_end()))
            .when(vertical && layout.rtl, |d| d.flex_row_reverse())
            .child(list)
            .children(panel)
            .into_any_element()
    }
}

// Build inside the keyed panel so GPUI scopes local state to this tab.
#[derive(IntoElement)]
struct Panel {
    render: RenderPanel,
    index: usize,
}

impl RenderOnce for Panel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        (self.render)(self.index, window, cx)
    }
}

/// Segmented tabs with an optional count beside each label.
#[deprecated(since = "0.0.2", note = "build a `TabBar` and call `Tab::count` on each tab")]
pub fn count_tabs(
    id: &'static str,
    tabs: Vec<(SharedString, Option<usize>)>,
    selected: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
    _cx: &App,
) -> TabBar {
    TabBar::new(id)
        .children(
            tabs.into_iter()
                .map(|(label, count)| Tab::new().label(label).count(count)),
        )
        .selected_index(selected)
        .on_select(move |i, window, cx| on_pick(*i, window, cx))
}

#[cfg(test)]
mod tests;
