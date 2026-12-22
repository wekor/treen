//! Manually activated tabs. Treen Base owns keyboard traversal and accessible state.
//!
//! Tabs share control heights with buttons. Compact tabs use the smallest theme inset.
//! The indicator tracks the selected tab's current layout and moves with GPUI springs.

use std::cell::Cell;
use std::rc::Rc;

use crate::{ActiveTheme as _, Sizable, Size};
use gpui::prelude::FluentBuilder as _;
use gpui::*;

use crate::style::{BORDER_WIDTH, inline_gap};

type OnPick = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

enum Selection {
    Index(usize),
    Id(ElementId),
}

/// A row of tabs with a controlled selection.
#[derive(IntoElement)]
#[must_use]
pub struct TabBar {
    id: ElementId,
    tabs: Vec<Tab>,
    selected: Option<Selection>,
    on_select: Option<OnPick>,
    size: Size,
    style: StyleRefinement,
}

impl TabBar {
    /// Create a tab bar with a stable interaction ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            tabs: Vec::new(),
            selected: None,
            on_select: None,
            size: Size::Medium,
            style: StyleRefinement::default(),
        }
    }

    /// Append a tab to the bar.
    pub fn child(mut self, tab: Tab) -> Self {
        self.tabs.push(tab);
        self
    }

    /// Append tabs in display order.
    pub fn children(mut self, tabs: impl IntoIterator<Item = Tab>) -> Self {
        self.tabs.extend(tabs);
        self
    }

    /// Select a tab by its zero-based index.
    pub fn selected_index(mut self, ix: usize) -> Self {
        self.selected = Some(Selection::Index(ix));
        self
    }

    /// Select a tab by its stable ID, even if it is added later in this builder.
    /// A missing ID leaves the bar unselected.
    pub fn selected_id(mut self, id: impl Into<ElementId>) -> Self {
        self.selected = Some(Selection::Id(id.into()));
        self
    }

    /// Receive the zero-based tab index on activation, including reselection. Focus alone is silent.
    pub fn on_select(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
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

/// A tab with a label and optional trailing content.
#[derive(Default)]
pub struct Tab {
    id: Option<ElementId>,
    label: Option<SharedString>,
    children: Vec<AnyElement>,
    disabled: bool,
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

    /// Set the tab's text label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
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

// The background paints before all tab labels. Its target is the selected
// tab's padding box, whose layout ID is valid only for this draw.
enum Indicator {
    Background(Rc<Cell<Option<LayoutId>>>),
    Target(Rc<Cell<Option<LayoutId>>>),
}

impl Indicator {
    fn pair() -> (Self, Self) {
        let target = Rc::new(Cell::new(None));
        (Self::Background(target.clone()), Self::Target(target))
    }
}

impl Element for Indicator {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            inset: Edges::<Length>::zero(),
            ..Style::default()
        };
        let id = window.request_layout(style, [], cx);
        if let Self::Target(target) = self {
            target.set(Some(id));
        }
        (id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let Self::Background(target) = self else { return None };
        let tab = window.layout_bounds(target.get()?);
        let at = tab.origin - bounds.origin;
        let theme = cx.theme();
        let spring = || SpringAnimation::new(theme.motion_tokens().spring_move).with_epsilon(0.1);
        let highlight = div()
            .absolute()
            .top(at.y)
            .h(tab.size.height)
            .rounded(theme.radius().sm)
            .bg(theme.background)
            .shadow(vec![crate::style::soft_layer(
                Hsla::black().opacity(if theme.is_dark() { 0.28 } else { 0.06 }),
            )])
            .with_spring("indicator-x", spring().to(at.x), |d, x| d.left(x))
            .with_spring("indicator-width", spring().to(tab.size.width), |d, width| {
                d.map_element(|d| d.w(width))
            });
        let mut layer = div().size_full().child(highlight).into_any_element();
        layer.prepaint_as_root(bounds.origin, bounds.size.map(AvailableSpace::Definite), window, cx);
        Some(layer)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        layer: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(layer) = layer {
            layer.paint(window, cx);
        }
    }
}

impl RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let selected = match self.selected {
            Some(Selection::Index(ix)) => (ix < self.tabs.len()).then_some(ix),
            Some(Selection::Id(id)) => self.tabs.iter().position(|tab| tab.id.as_ref() == Some(&id)),
            None => None,
        };
        let (mut list, controls) = treen_base::tab_list_with_ids(
            self.id.clone(),
            selected,
            &self.tabs,
            |tab| tab.id.as_ref(),
            |tab| tab.disabled,
            window,
            cx,
        );
        let theme = cx.theme();
        let gap = self.size.control_gap(theme);
        let inset = match self.size {
            Size::XSmall | Size::Small => theme.space().xxs,
            _ => gap * 0.5,
        };
        let text = theme.foreground;
        let ring = theme.ring;
        let (highlight, mut target) = selected.map(|_| Indicator::pair()).unzip();
        let tabs = self
            .tabs
            .into_iter()
            .zip(controls)
            .enumerate()
            .map(|(ix, (tab, control))| {
                let picked = selected == Some(ix);
                let on_select = self.on_select.clone();
                control
                    .flex()
                    .items_center()
                    .justify_center()
                    .line_height(relative(1.))
                    .when_some(tab.label.clone(), |t, l| t.accessibility_label(l))
                    .flex_1()
                    .h_full()
                    .gap(gap)
                    .px(inline_gap(theme))
                    .rounded(theme.radius().sm)
                    .border(BORDER_WIDTH)
                    .border_color(gpui::transparent_black())
                    .text_size(self.size.control_text_size(theme))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .text_color(text.opacity(0.6))
                    .when(!tab.disabled && !picked, |t| {
                        t.cursor_pointer().hover(move |s| s.text_color(text))
                    })
                    .focus_visible(move |s| s.border_color(ring))
                    .when(picked, |t| t.text_color(text).children(target.take()))
                    .when(tab.disabled, |t| t.opacity(theme.tokens().disabled_opacity))
                    .when_some(on_select.filter(|_| !tab.disabled), |t, f| {
                        t.on_click(move |_, window, cx| f(&ix, window, cx))
                    })
                    .children(tab.label)
                    .children(tab.children)
            });
        list = list
            .relative()
            .flex()
            .when(crate::LayoutDirection::global(cx).is_rtl(), |list| {
                list.flex_row_reverse()
            })
            .items_center()
            .h(self.size.control_height(theme))
            .p(inset)
            .rounded(theme.radius().md)
            .bg(theme.muted);
        list.style().refine(&self.style);
        list.children(highlight).children(tabs)
    }
}

/// Segmented tabs with an optional count beside each label.
pub fn count_tabs(
    id: &'static str,
    tabs: Vec<(SharedString, Option<usize>)>,
    selected: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> TabBar {
    // Omit unknown counts until the data arrives.
    TabBar::new(id)
        .children(tabs.into_iter().map(|(label, count)| {
            Tab::new().label(label).children(count.map(|n| {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(n.to_string())
            }))
        }))
        .selected_index(selected)
        .on_select(move |i, window, cx| on_pick(*i, window, cx))
}

#[cfg(test)]
mod tests {
    use super::{Tab, TabBar};
    use crate::Sizable as _;
    use gpui::{
        Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px,
    };

    #[test]
    fn selection_and_change_handlers_are_replaced_while_button_listeners_append() {
        use crate::{
            Button, Checkbox, Switch,
            tests::{press, themed_app},
        };
        use gpui::*;
        #[derive(Default)]
        struct Host(Vec<&'static str>);
        impl Render for Host {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .w(px(280.))
                    .flex()
                    .flex_col()
                    .child(
                        TabBar::new("bar")
                            .selected_index(0)
                            .child(Tab::new().label("One"))
                            .on_select(|_, _, _| panic!("replaced tab handler ran"))
                            .on_select(cx.listener(|host, &ix, _, _| {
                                assert_eq!(ix, 0);
                                host.0.push("reselect");
                            })),
                    )
                    .child(
                        Checkbox::new("check")
                            .label("Check")
                            .on_change(|_, _, _| panic!("replaced checkbox handler ran"))
                            .on_change(cx.listener(|host, &next: &bool, _, _| {
                                assert!(next);
                                host.0.push("check");
                            })),
                    )
                    .child(
                        Switch::new("toggle")
                            .checked(true)
                            .on_change(|_, _, _| panic!("replaced switch handler ran"))
                            .on_change(cx.listener(|host, &next: &bool, _, _| {
                                assert!(!next);
                                host.0.push("switch");
                            })),
                    )
                    .child(
                        Button::new("button")
                            .label("Button")
                            .on_click(cx.listener(|host, _, _, _| host.0.push("first")))
                            .on_click(cx.listener(|host, _, _, _| host.0.push("second"))),
                    )
            }
        }
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Host::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        for _ in 0..4 {
            cx.update(|w, cx| {
                w.focus_next(cx);
                w.draw(cx).clear(cx);
            });
            press(cx, "space");
        }
        cx.update(|_, cx| assert_eq!(view.read(cx).0, ["reselect", "check", "switch", "first", "second"]));
    }

    #[test]
    fn keyed_tabs_keep_focus_when_moved_and_fall_back_when_removed_or_disabled() {
        struct Host {
            keys: Vec<&'static str>,
            disabled: Option<&'static str>,
            picks: Vec<&'static str>,
        }
        impl Render for Host {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                TabBar::new("tabs")
                    .selected_id("a")
                    .children(self.keys.iter().map(|&key| {
                        Tab::new()
                            .id(key)
                            .label("Same label")
                            .disabled(self.disabled == Some(key))
                    }))
                    .on_select(cx.listener(|host, &i, _, _| host.picks.push(host.keys[i])))
            }
        }
        let mut app = crate::tests::themed_app();
        let (view, cx) = app.add_window_view(|_, _| Host {
            keys: vec!["a", "b"],
            disabled: None,
            picks: Vec::new(),
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.focus_next(cx);
        });
        crate::tests::press(cx, "right");
        for (keys, disabled, expected) in [
            (vec!["x", "a", "b"], None, "b"),
            (vec!["b", "x", "a"], None, "b"),
            (vec!["x", "a"], None, "a"),
            (vec!["x", "a"], Some("a"), "x"),
        ] {
            cx.update(|w, cx| {
                view.update(cx, |host, cx| {
                    host.keys = keys;
                    host.disabled = disabled;
                    cx.notify();
                });
                w.draw(cx).clear(cx);
            });
            crate::tests::press(cx, "enter");
            cx.update(|_, cx| {
                view.update(cx, |host, _| {
                    assert_eq!(host.picks, [expected]);
                    host.picks.clear();
                })
            });
        }
    }

    #[test]
    fn horizontal_keys_follow_visual_order_but_home_end_and_picks_use_logical_indices() {
        use crate::{
            LayoutDirection,
            tests::{press, themed_app},
        };
        struct Bar(Vec<usize>);
        impl Render for Bar {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                TabBar::new("bar")
                    .selected_index(0)
                    .children(["first", "skip", "middle", "last"].map(|name| {
                        Tab::new()
                            .id(name)
                            .disabled(name == "skip")
                            .child(div().w(px(32.)).h(px(12.)).debug_selector(|| name.into()))
                    }))
                    .on_select(cx.listener(|bar, &ix, _, _| bar.0.push(ix)))
            }
        }
        let mut app = themed_app();
        let (bar, cx) = app.add_window_view(|_, _| Bar(Vec::new()));
        for (direction, next, previous) in [
            (LayoutDirection::Rtl, "left", "right"),
            (LayoutDirection::Ltr, "right", "left"),
        ] {
            cx.update(|w, cx| {
                direction.set_global(cx);
                w.draw(cx).clear(cx);
                if w.focused(cx).is_none() {
                    w.focus_next(cx);
                }
            });
            let first = cx.debug_bounds("first").unwrap().left();
            let last = cx.debug_bounds("last").unwrap().left();
            assert_eq!(first > last, direction.is_rtl());
            for key in ["home", next, "enter", previous, "enter", "end", "enter", next, "enter"] {
                press(cx, key);
            }
            cx.update(|_, cx| bar.update(cx, |bar, _| assert_eq!(std::mem::take(&mut bar.0), [2, 0, 3, 0])));
        }
    }

    #[test]
    fn indicator_tracks_width_order_and_direction_in_the_same_frame() {
        use crate::{ActiveTheme as _, LayoutDirection};
        struct Bar {
            width: f32,
            order: [&'static str; 2],
        }
        impl Render for Bar {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().child(
                    TabBar::new("tabs")
                        .w(px(self.width))
                        .selected_id("b")
                        .children(self.order.map(|id| {
                            Tab::new()
                                .id(id)
                                .child(div().size(px(12.)).debug_selector(|| id.into()))
                        })),
                )
            }
        }
        let mut app = crate::tests::themed_app();
        app.update(|cx| cx.set_reduce_motion(true));
        let (view, cx) = app.add_window_view(|_, _| Bar {
            width: 192.,
            order: ["a", "b"],
        });
        for (width, order, direction) in [
            (192., ["a", "b"], LayoutDirection::Ltr),
            (240., ["a", "b"], LayoutDirection::Ltr),
            (240., ["a", "b"], LayoutDirection::Rtl),
            (184., ["b", "a"], LayoutDirection::Rtl),
            (184., ["a", "c"], LayoutDirection::Ltr),
        ] {
            let indicator = cx.update(|w, cx| {
                direction.set_global(cx);
                view.update(cx, |bar, cx| {
                    *bar = Bar { width, order };
                    cx.notify();
                });
                w.draw(cx).clear(cx);
                w.painted_quads()
                    .iter()
                    .find(|q| q.background.as_solid() == Some(cx.theme().background))
                    .map(|q| {
                        (
                            q.bounds.center().x.as_f32() / w.scale_factor(),
                            q.bounds.size.width.as_f32() / w.scale_factor(),
                        )
                    })
            });
            if let Some(tab) = cx.debug_bounds("b") {
                let (center, span) = indicator.expect("selection background");
                assert!((center - tab.center().x.as_f32()).abs() <= 1.);
                assert_eq!(span, width * 0.5 - 5.);
            } else {
                assert!(indicator.is_none());
            }
        }
    }

    #[test]
    fn selection_animates_then_stops_and_reduced_motion_snaps() {
        use crate::ActiveTheme as _;
        use std::time::Duration;
        struct Bar(usize);
        impl Render for Bar {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().child(
                    TabBar::new("tabs")
                        .w(px(200.))
                        .selected_index(self.0)
                        .children(["a", "b"].map(|id| Tab::new().id(id).label(id))),
                )
            }
        }
        let mut app = crate::tests::themed_app();
        let (view, cx) = app.add_window_view(|_, _| Bar(0));
        let mut sample = |index, elapsed, reduced| {
            cx.executor().advance_clock(Duration::from_millis(elapsed));
            cx.update(|w, cx| {
                w.simulate_next_frame(cx);
                cx.set_reduce_motion(reduced);
                view.update(cx, |bar, cx| {
                    bar.0 = index;
                    cx.notify();
                });
                w.draw(cx).clear(cx);
                let x = w
                    .painted_quads()
                    .iter()
                    .find(|q| q.background.as_solid() == Some(cx.theme().background))
                    .expect("selection background")
                    .bounds
                    .origin
                    .x
                    .as_f32()
                    / w.scale_factor();
                (x, w.simulate_next_frame(cx))
            })
        };
        let (first, _) = sample(0, 0, false);
        let (start, pending) = sample(1, 0, false);
        assert_eq!(start, first);
        assert!(pending > 0);
        let (middle, _) = sample(1, 50, false);
        let (end, pending) = sample(1, 2000, false);
        assert!(first < middle && middle < end);
        assert_eq!(pending, 0);
        assert_eq!(sample(0, 0, true), (first, 0));
    }

    #[test]
    fn tab_padding_follows_the_installed_spacing_scale() {
        struct Bars;

        impl Render for Bars {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let bar = |name: &'static str| {
                    let fill = div().debug_selector(|| name.into()).size_full();
                    TabBar::new(name).child(Tab::new().child(fill))
                };
                div().flex().flex_col().child(bar("small").small()).child(bar("medium"))
            }
        }

        let mut app = crate::tests::themed_app();
        let (_, cx) = app.add_window_view(|_, _| Bars);
        for (xxs, small, medium) in [(2., 22., 24.), (4., 18., 22.)] {
            cx.update(|window, cx| {
                let mut config = treen_theme::ThemeConfig::default();
                config.tokens.spacing.xxs = px(xxs);
                config.resolve().unwrap().install(cx);
                window.refresh();
                window.draw(cx).clear(cx);
            });
            assert_eq!(cx.debug_bounds("small").unwrap().size.height, px(small));
            assert_eq!(cx.debug_bounds("medium").unwrap().size.height, px(medium));
        }
    }
}
