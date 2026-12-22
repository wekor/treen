use super::Resizable;
use crate::tests::{accessibility_nodes, drag_before_draw, press, themed_app};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Along, Axis, Context, IntoElement, Modifiers, MouseButton, Pixels, Render, Styled, Window, canvas, div, point, px,
};
use std::rc::Rc;

struct Panes {
    axis: Axis,
    width: Pixels,
    preferred: Pixels,
    fixed: bool,
    actual: Rc<std::cell::Cell<Pixels>>,
}

impl Render for Panes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actual = self.actual.clone();
        let axis = self.axis;
        let first = canvas(move |b, _, _| actual.set(b.size.along(axis)), |_, _, _, _| {}).size_full();
        Resizable::new("split", first, div())
            .size(self.width)
            .axis(axis)
            .position(self.preferred)
            .limits(px(60.)..=px(250.))
            .min_secondary(px(80.))
            .accessibility_label("Files")
            .when(!self.fixed, |s| {
                s.on_resize(cx.listener(|this, &v, _, cx| {
                    this.preferred = v;
                    cx.notify();
                }))
            })
    }
}

fn panes(axis: Axis) -> Panes {
    Panes {
        axis,
        width: px(300.),
        preferred: px(120.),
        fixed: false,
        actual: Rc::default(),
    }
}

#[test]
fn changing_the_hit_area_keeps_the_divider_centered_on_both_axes() {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| panes(axis));
        let at = |x| point(px(30.), px(30.)).apply_along(axis, |_| px(x));
        let mods = Modifiers::default();
        for (width, expected) in [(8., 120.), (20., 140.)] {
            cx.update(|w, cx| {
                let mut config = treen_theme::ThemeConfig::default();
                config.tokens.metrics.splitter_hit_size = px(width);
                config.resolve().unwrap().install(cx);
                w.refresh();
                w.draw(cx).clear(cx);
                assert_eq!(view.read(cx).actual.get(), px(120.));
            });
            cx.simulate_mouse_down(at(128.), MouseButton::Left, mods);
            cx.simulate_mouse_move(at(148.), Some(MouseButton::Left), mods);
            cx.simulate_mouse_up(at(148.), MouseButton::Left, mods);
            cx.update(|_, cx| assert_eq!(view.read(cx).preferred, px(expected)));
        }
    }
}

#[test]
fn drag_keeps_the_grab_offset_and_stops_on_release_or_disable() {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| panes(axis));
        let at = |x| point(px(30.), px(30.)).apply_along(axis, |_| px(x));
        let mods = Modifiers::default();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_mouse_down(at(122.), MouseButton::Left, mods);
        drag_before_draw(cx, &[at(160.), at(122.)]);
        cx.update(|_, cx| assert_eq!(view.read(cx).preferred, px(120.)));
        for (x, expected) in [(160., 158.), (500., 220.), (-10., 60.)] {
            cx.simulate_mouse_move(at(x), Some(MouseButton::Left), mods);
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                assert_eq!(view.read(cx).actual.get(), px(expected));
            });
        }
        cx.simulate_mouse_up(at(-10.), MouseButton::Left, mods);
        cx.simulate_mouse_move(at(160.), Some(MouseButton::Left), mods);
        cx.update(|_, cx| assert_eq!(view.read(cx).preferred, px(60.)));
        cx.simulate_mouse_down(at(60.), MouseButton::Left, mods);
        cx.simulate_event(gpui::MouseExitEvent::default());
        cx.simulate_mouse_move(at(130.), Some(MouseButton::Left), mods);
        cx.update(|_, cx| assert_eq!(view.read(cx).preferred, px(60.)));
        cx.simulate_mouse_down(at(60.), MouseButton::Left, mods);
        for fixed in [true, false] {
            view.update(cx, |p, cx| {
                p.fixed = fixed;
                cx.notify();
            });
            cx.update(|w, cx| w.draw(cx).clear(cx));
        }
        cx.simulate_mouse_move(at(130.), Some(MouseButton::Left), mods);
        cx.update(|_, cx| assert_eq!(view.read(cx).preferred, px(60.)));
    }
}

#[test]
fn keyboard_and_accessibility_use_the_measured_limits_without_erasing_the_preference() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| panes(Axis::Horizontal));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    for (key, expected) in [("right", 128.), ("down", 128.), ("home", 60.), ("end", 220.)] {
        press(cx, key);
        cx.update(|_, cx| assert_eq!(view.read(cx).preferred, px(expected)));
    }
    cx.update(|_, cx| crate::LayoutDirection::Rtl.set_global(cx));
    for (key, expected) in [("left", 212.), ("right", 220.)] {
        press(cx, key);
        cx.update(|_, cx| assert_eq!(view.read(cx).preferred, px(expected)));
    }
    for (size, expected) in [(180., 100.), (100., 20.), (50., 0.), (400., 220.)] {
        view.update(cx, |p, cx| {
            p.width = px(size);
            cx.notify();
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert_eq!(view.read(cx).actual.get(), px(expected));
            let tree = accessibility_nodes(w);
            let handle = tree
                .values()
                .map(|n| &n["aria"])
                .find(|a| a["role"] == "Splitter")
                .unwrap();
            assert_eq!(handle["label"], "Files");
            assert_eq!(handle["numeric_value"], expected);
            assert_eq!(handle["max_numeric_value"], (size - 80_f32).clamp(0., 250.));
            assert_eq!(view.read(cx).preferred, px(220.));
        });
    }
}

#[test]
fn collapse_transitions_to_a_fixed_rail_without_changing_the_expanded_size() {
    use crate::ActiveTheme as _;
    struct Rail(bool);
    impl Render for Rail {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Resizable::new("rail", div(), div())
                .position(px(280.))
                .limits(px(200.)..=px(360.))
                .collapsed(self.0, px(48.))
                .on_resize(|_, _, _| panic!("a transition is not a user edit"))
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Rail(false));
    cx.simulate_accessibility_activation();
    let clock = cx.executor();
    let half = cx.update(|_, cx| cx.theme().motion_tokens().duration_panel / 2);
    let mut width = |collapsed, reduced| {
        cx.update(|w, cx| {
            cx.set_reduce_motion(reduced);
            view.update(cx, |rail, _| rail.0 = collapsed);
            w.refresh();
            w.draw(cx).clear(cx);
            let tree = accessibility_nodes(w);
            let splitter = tree
                .values()
                .map(|node| &node["aria"])
                .find(|a| a["role"] == "Splitter")
                .unwrap();
            if collapsed {
                assert!(splitter["on_action"].is_null());
            }
            splitter["numeric_value"].as_f64().unwrap()
        })
    };
    assert_eq!(width(false, false), 280.);
    assert_eq!(width(true, false), 280.);
    clock.advance_clock(half);
    assert_eq!(width(true, false), 164.);
    clock.advance_clock(half);
    assert_eq!(width(true, false), 48.);
    assert_eq!(width(false, true), 280.);
}

struct Workspace {
    axis: Axis,
    weights: [f32; 4],
    actual: Rc<std::cell::Cell<[Pixels; 4]>>,
    hidden: bool,
    updates: usize,
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::{ResizableGroup, ResizablePanel};
        let axis = self.axis;
        let panels = self.weights.into_iter().enumerate().map(|(i, weight)| {
            let actual = self.actual.clone();
            let content = canvas(
                move |b, _, _| {
                    let mut sizes = actual.get();
                    sizes[i] = b.size.along(axis);
                    actual.set(sizes);
                },
                |_, _, _, _| {},
            )
            .size_full();
            let panel = ResizablePanel::new(i, content)
                .weight(weight)
                .visible(!(i == 2 && self.hidden));
            match i {
                1 => panel.fixed(px(60.)),
                2 => panel.limits(px(80.)..=px(200.)),
                _ => panel.limits(px(60.)..=px(240.)),
            }
        });
        ResizableGroup::new("workspace")
            .size(px(360.))
            .axis(axis)
            .panels(panels)
            .on_resize(cx.listener(|this, v: &[f32], _, cx| {
                this.weights.copy_from_slice(v);
                this.updates += 1;
                cx.notify();
            }))
    }
}

#[test]
fn group_shares_space_across_limits_and_restores_hidden_weights() {
    for (axis, grow, shrink) in [(Axis::Horizontal, "right", "left"), (Axis::Vertical, "down", "up")] {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Workspace {
            axis,
            weights: [1.; 4],
            actual: Rc::default(),
            hidden: false,
            updates: 0,
        });
        let at = |x| point(px(20.), px(20.)).apply_along(axis, |_| px(x));
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, cx| {
                let sizes = &view.read(cx).actual;
                sizes.set([px(0.); 4]);
                w.refresh();
                w.draw(cx).clear(cx);
                view.read(cx).actual.get().map(f32::from)
            })
        };
        let mods = Modifiers::default();
        assert_eq!(draw(cx), [100., 60., 100., 100.]);
        cx.simulate_mouse_down(at(100.), MouseButton::Left, mods);
        cx.simulate_mouse_move(at(145.), Some(MouseButton::Left), mods);
        assert_eq!(draw(cx), [145., 60., 80., 75.]);
        cx.simulate_mouse_up(at(145.), MouseButton::Left, mods);
        view.update(cx, |host, cx| {
            host.weights = [1.; 4];
            host.hidden = true;
            cx.notify();
        });
        assert_eq!(draw(cx), [150., 60., 0., 150.]);
        cx.simulate_mouse_down(at(150.), MouseButton::Left, mods);
        cx.simulate_mouse_move(at(180.), Some(MouseButton::Left), mods);
        cx.simulate_mouse_up(at(180.), MouseButton::Left, mods);
        assert_eq!(draw(cx), [180., 60., 0., 120.]);
        view.update(cx, |host, cx| {
            assert_eq!(host.updates, 2);
            assert_eq!(host.weights[1..=2], [1., 1.]);
            host.hidden = false;
            cx.notify();
        });
        assert_eq!(draw(cx), [120., 60., 100., 80.]);
        press(cx, grow);
        assert_eq!(draw(cx), [128., 60., 92., 80.]);
        press(cx, shrink);
        assert_eq!(draw(cx), [120., 60., 100., 80.]);
        press(cx, "home");
        assert_eq!(draw(cx), [60., 60., 160., 80.]);
    }
}

#[test]
fn dynamic_groups_expose_only_handles_that_can_transfer_space() {
    use crate::{ResizableGroup, ResizablePanel};
    struct Layout(usize);
    impl Render for Layout {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            ResizableGroup::new("layout")
                .size(px(360.))
                .panel(ResizablePanel::new("rail", div()).fixed(px(60.)))
                .panels((0..self.0).map(|i| ResizablePanel::new(i, div()).weight(0.)))
                .on_resize(|_, _, _| panic!("adding a pane is not a resize request"))
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Layout(0));
    cx.simulate_accessibility_activation();
    for n in [0, 1, 3, 2, 0] {
        cx.update(|w, cx| {
            view.update(cx, |host, cx| {
                host.0 = n;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let handles: Vec<_> = nodes
                .values()
                .map(|node| &node["aria"])
                .filter(|a| a["role"] == "Splitter")
                .collect();
            assert_eq!(handles.len(), n);
            let mut active: Vec<_> = handles
                .iter()
                .filter(|a| !a["on_action"].is_null())
                .map(|a| a["numeric_value"].as_f64().unwrap() as usize)
                .collect();
            active.sort_unstable();
            assert_eq!(active, (1..n).map(|i| 60 + 300 * i / n).collect::<Vec<_>>());
        });
    }
}
