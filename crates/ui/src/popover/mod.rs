//! A non-modal panel attached to a Treen button. The caller can control visibility and style the panel.

use std::rc::Rc;

use crate::ActiveTheme as _;
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::{PopoverChange, PopoverState};

use crate::{overlay::popup, surface_shadow};

/// Space between the trigger and the panel or its arrow tip.
const OFFSET: Pixels = px(4.);
/// Depth of the arrow beyond the panel edge.
const ARROW: Pixels = px(6.);
/// Initial displacement toward the trigger in pixels.
const TRAVEL: Pixels = px(8.);

type Content = Box<dyn FnOnce(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> AnyElement>;

/// A panel opening from its trigger.
#[derive(IntoElement)]
#[must_use]
pub struct Popover {
    id: ElementId,
    anchor: Anchor,
    offset: Option<Pixels>,
    arrow: bool,
    open: Option<bool>,
    on_open_change: Option<PopoverChange>,
    trigger: Option<crate::Button>,
    name: Option<SharedString>,
    content: Option<Content>,
    style: StyleRefinement,
}

impl Popover {
    /// Name the dialog independently of the trigger.
    pub fn accessibility_label(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Create a popover with a stable interaction ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            anchor: Anchor::TopLeft,
            offset: None,
            arrow: false,
            open: None,
            on_open_change: None,
            trigger: None,
            name: None,
            content: None,
            style: StyleRefinement::default(),
        }
    }

    /// Choose the anchor. `TopLeft` aligns the panel with the trigger's left edge below it.
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// Set the gap between the trigger and the panel.
    pub fn offset(mut self, offset: Pixels) -> Self {
        self.offset = Some(offset);
        self
    }

    /// A point toward the trigger.
    pub fn arrow(mut self, arrow: bool) -> Self {
        self.arrow = arrow;
        self
    }

    /// What opens it; it shows itself selected while the popover is open.
    pub fn trigger(mut self, trigger: impl Into<crate::Button>) -> Self {
        self.trigger = Some(trigger.into());
        self
    }

    /// Supply the open state with [Self::on_open_change]. Omit it for internal state management.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Handle requests to open or close the popover.
    pub fn on_open_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }

    /// Build visible content during prepaint, after the trigger's bounds are known.
    /// Call `dismiss` on the popover state to request closure.
    pub fn content<E: IntoElement>(
        mut self,
        f: impl FnOnce(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> E + 'static,
    ) -> Self {
        self.content = Some(Box::new(move |state, window, cx| {
            f(state, window, cx).into_any_element()
        }));
        self
    }
}

impl Styled for Popover {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let space = cx.theme().space();
        let Some(mut trigger) = self.trigger else {
            return div().into_any_element();
        };
        let disabled = trigger.is_disabled();
        let focus = trigger.trigger_focus(window, cx);
        let state = PopoverState::mount(
            self.id.clone(),
            focus,
            if disabled { Some(false) } else { self.open },
            self.on_open_change,
            window,
            cx,
        );
        let open = state.read(cx).is_open();
        let selected = trigger.is_selected();
        let toggle = state.clone();
        let trigger = trigger
            .selected(selected || open)
            .aria_expanded(open)
            .on_click(move |_, window, cx| {
                toggle.update(cx, |s, cx| s.toggle(window, cx));
                cx.stop_propagation();
            });
        let content_state = state.clone();
        PopoverState::host_with_panel(state, self.id, cx, move |bounds, panel, window, cx| {
            let anchor = self.anchor;
            let gap = self.offset.unwrap_or(OFFSET) + if self.arrow { ARROW } else { px(0.) };
            let content = self
                .content
                .map(|build| content_state.update(cx, |s, cx| build(s, window, cx)));
            let bg = cx.theme().popover;
            let ring = cx.theme().foreground.opacity(0.1);
            let mut panel = panel
                .when_some(self.name, |panel, name| panel.aria_label(name))
                .relative()
                .flex()
                .flex_col()
                .gap(space.lg)
                .p(space.lg)
                .rounded(cx.theme().radius().md)
                .bg(bg)
                .text_color(cx.theme().popover_foreground)
                .text_sm()
                .shadow(surface_shadow(cx))
                .children(content)
                .when(self.arrow, |d| d.child(arrow_canvas(anchor, bounds, bg, ring)));
            panel.style().refine(&self.style);
            let travel = match anchor {
                Anchor::BottomLeft | Anchor::BottomCenter | Anchor::BottomRight => TRAVEL,
                Anchor::TopLeft | Anchor::TopCenter | Anchor::TopRight => -TRAVEL,
                Anchor::LeftCenter | Anchor::RightCenter => Pixels::ZERO,
            };
            let panel = panel.with_animation(
                "popover-in",
                Animation::new(cx.theme().motion_tokens().duration_popup),
                crate::animation::fade_slide(travel),
            );
            popup::show(bounds, anchor, gap, panel, window, cx);
        })
        .relative()
        .child(trigger)
        .into_any_element()
    }
}

/// Draw a pointer on the edge facing the trigger, including after GPUI flips the panel.
fn arrow_canvas(anchor: Anchor, trigger: Bounds<Pixels>, bg: Hsla, ring: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let side = matches!(anchor, Anchor::LeftCenter | Anchor::RightCenter);
            let axis = if side { Axis::Horizontal } else { Axis::Vertical };
            let along = axis.invert();
            let at = |x, y| if side { point(y, x) } else { point(x, y) };
            let target = trigger.corner(anchor).along(along);
            let inset = cx.theme().radius().md + ARROW;
            let start = bounds.origin.along(along) + inset;
            let end = bounds.bottom_right().along(along) - inset;
            if start > end {
                return;
            }
            let x = target.clamp(start, end);
            let (edge, direction) = if bounds.center().along(axis) > trigger.center().along(axis) {
                (bounds.origin.along(axis), -1.)
            } else {
                (bounds.bottom_right().along(axis), 1.)
            };
            let points = [
                at(x - ARROW, edge),
                at(x, edge + ARROW * direction),
                at(x + ARROW, edge),
            ];
            let mut fill = PathBuilder::fill();
            fill.move_to(points[0]);
            fill.line_to(points[1]);
            fill.line_to(points[2]);
            fill.close();
            if let Ok(path) = fill.build() {
                window.paint_path(path, bg);
            }
            // Cover the panel border at the base before drawing the two outer edges.
            let cover = Bounds::from_corners(
                at(x - ARROW + px(1.), edge - px(1.)),
                at(x + ARROW - px(1.), edge + px(1.)),
            );
            window.paint_quad(gpui::fill(cover, bg));
            let mut outline = PathBuilder::stroke(px(1.));
            outline.move_to(points[0]);
            outline.line_to(points[1]);
            outline.line_to(points[2]);
            if let Ok(path) = outline.build() {
                window.paint_path(path, ring);
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use crate::{
        Button, Popover,
        tests::{accessibility_nodes, press, themed_app},
    };
    use gpui::{
        Anchor, Context, FocusHandle, InteractiveElement, IntoElement, Modifiers, Render, Styled, Window, canvas, div,
        point, px,
    };

    struct Form {
        trigger: FocusHandle,
        search: FocusHandle,
        accept: bool,
        open: bool,
        requests: Vec<bool>,
    }

    impl Render for Form {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let search = self.search.clone();
            Popover::new("options")
                .trigger(Button::new("add").label("Add").track_focus(&self.trigger).w(px(120.)))
                .open(self.open)
                .on_open_change(cx.listener(|s, &open, window, cx| {
                    s.requests.push(open);
                    if s.accept {
                        s.open = open;
                        if open {
                            s.search.focus(window, cx);
                        }
                        cx.notify();
                    }
                }))
                .content(move |_, _, _| div().id("search").track_focus(&search).size(px(60.)))
        }
    }

    #[test]
    fn controlled_requests_can_be_declined_and_the_owner_can_focus_an_editor() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, cx| Form {
            trigger: cx.focus_handle(),
            search: cx.focus_handle(),
            accept: false,
            open: false,
            requests: vec![],
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let trigger = point(px(20.), px(12.));
        cx.simulate_click(trigger, Modifiers::default());
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert_eq!(view.read(cx).requests, [true]);
            assert!(!view.read(cx).search.is_focused(w));
            view.update(cx, |s, _| s.accept = true);
        });
        cx.simulate_click(trigger, Modifiers::default());
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert_eq!(view.read(cx).requests, [true, true]);
            assert!(view.read(cx).search.is_focused(w));
            let nodes = accessibility_nodes(w);
            assert_eq!(nodes.values().filter(|n| n["aria"]["role"] == "Dialog").count(), 1);
            assert_eq!(nodes.values().filter(|n| n["aria"]["role"] == "Button").count(), 1);
        });
        press(cx, "escape");
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert_eq!(view.read(cx).requests, [true, true, false]);
            assert!(!view.read(cx).open);
            assert!(view.read(cx).trigger.is_focused(w));
        });
    }

    #[test]
    fn nested_menus_receive_clicks_outside_the_panel_and_dismiss_inside_out() {
        use crate::{
            Select, SelectState, SelectableItem,
            menu::{DropdownMenu, PopupMenuItem},
        };
        use gpui::{
            AnyElement, App, AppContext as _, Entity, MouseButton, ParentElement as _, SharedString, VisualTestContext,
        };
        use std::{cell::Cell, rc::Rc};

        #[derive(Clone)]
        struct OptionRow(&'static str);
        impl SelectableItem for OptionRow {
            type Value = &'static str;
            fn value(&self) -> &Self::Value {
                &self.0
            }
            fn label(&self) -> SharedString {
                self.0.into()
            }
            fn render_item(&self, _: &App) -> Option<AnyElement> {
                let id = self.0;
                Some(div().debug_selector(move || id.into()).size(px(16.)).into_any_element())
            }
        }

        struct Host {
            select: Entity<SelectState<OptionRow>>,
            dropdown: bool,
            clicked: Rc<Cell<usize>>,
            requests: Vec<bool>,
            left: gpui::Pixels,
        }
        impl Render for Host {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let select = self.select.clone();
                let clicked = self.clicked.clone();
                let dropdown = self.dropdown;
                div().p(px(20.)).pl(self.left).child(
                    Popover::new("options")
                        .trigger(Button::new("show").label("Open").debug_selector(|| "show".into()))
                        .on_open_change(cx.listener(|host, &open, _, _| host.requests.push(open)))
                        .content(move |_, _, _| {
                            if dropdown {
                                Button::new("menu")
                                    .label("Menu")
                                    .debug_selector(|| "trigger".into())
                                    .dropdown_menu(move |m, _, _| {
                                        let clicked = clicked.clone();
                                        m.item(PopupMenuItem::new("A")).item(
                                            PopupMenuItem::element(|_, _| {
                                                div().size(px(16.)).debug_selector(|| "B".into())
                                            })
                                            .on_click(move |_, _, _| clicked.set(clicked.get() + 1)),
                                        )
                                    })
                                    .into_any_element()
                            } else {
                                div()
                                    .w(px(180.))
                                    .debug_selector(|| "trigger".into())
                                    .child(Select::new(&select))
                                    .into_any_element()
                            }
                        }),
                )
            }
        }

        fn draw(cx: &mut VisualTestContext) {
            cx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            });
        }
        fn click(cx: &mut VisualTestContext, id: &'static str) {
            let at = cx.debug_bounds(id).unwrap().center();
            cx.simulate_click(at, Modifiers::default());
            draw(cx);
        }
        for (dropdown, redraw) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut app = themed_app();
            app.update(|cx| cx.set_reduce_motion(true));
            let (host, cx) = app.add_window_view(|_, cx| Host {
                select: cx.new(|cx| SelectState::new(vec![OptionRow("A"), OptionRow("B")], None, cx)),
                dropdown,
                clicked: Default::default(),
                requests: vec![],
                left: px(20.),
            });
            draw(cx);
            click(cx, "show");
            click(cx, "trigger");
            let before = cx.debug_bounds("B").unwrap().center();
            host.update(cx, |host, cx| {
                host.left += px(80.);
                cx.notify();
            });
            draw(cx);
            let option = cx.debug_bounds("B").unwrap().center();
            assert_eq!(option.x, before.x + px(80.));
            cx.simulate_mouse_down(option, MouseButton::Left, Modifiers::default());
            if redraw {
                draw(cx);
            }
            cx.simulate_mouse_up(option, MouseButton::Left, Modifiers::default());
            draw(cx);
            cx.update(|_, cx| {
                let host = host.read(cx);
                assert_eq!(host.requests, [true]);
                if dropdown {
                    assert_eq!(host.clicked.get(), 1);
                } else {
                    assert_eq!(host.select.read(cx).selected_value(), Some(&"B"));
                }
            });
            click(cx, "trigger");
            press(cx, "escape");
            draw(cx);
            assert!(cx.debug_bounds("trigger").is_some());
            assert!(cx.debug_bounds("B").is_none());
            press(cx, "escape");
            draw(cx);
            assert!(cx.debug_bounds("trigger").is_none());
            click(cx, "show");
            assert!(cx.debug_bounds("B").is_none());
            click(cx, "trigger");
            cx.simulate_click(point(px(400.), px(300.)), Modifiers::default());
            draw(cx);
            cx.update(|_, cx| assert_eq!(host.read(cx).requests, [true, false, true, false]));
            click(cx, "show");
            assert!(cx.debug_bounds("B").is_none());
        }
    }

    #[test]
    fn a_panel_at_the_top_left_stays_in_view_and_closes_once_on_outside_press() {
        struct Edge(Vec<bool>);

        impl Render for Edge {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                Popover::new("edge")
                    .overflow_hidden()
                    .trigger(Button::new("show").label("Show"))
                    .anchor(Anchor::BottomRight)
                    .on_open_change(cx.listener(|s, &open, _, _| s.0.push(open)))
                    .content(|_, _, _| {
                        canvas(
                            |bounds, w, _| {
                                assert!(bounds.left() >= px(0.) && bounds.top() >= px(0.));
                                assert!(bounds.right() <= w.viewport_size().width);
                                assert!(bounds.bottom() <= w.viewport_size().height);
                            },
                            |_, (), _, _| {},
                        )
                        .size(px(80.))
                    })
            }
        }

        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Edge(Vec::new()));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        for (position, visible) in [(point(px(12.), px(12.)), true), (point(px(300.), px(180.)), false)] {
            cx.simulate_click(position, Modifiers::default());
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                assert_eq!(
                    accessibility_nodes(w)
                        .values()
                        .any(|node| node["aria"]["role"] == "Dialog"),
                    visible
                );
            });
        }
        cx.update(|_, cx| assert_eq!(view.read(cx).0, [true, false]));
    }
}
