use super::Slider;
use crate::{
    ActiveTheme as _, Field,
    tests::{accessibility_nodes, drag_before_draw, press, themed_app},
};
use gpui::{
    Along, Axis, Context, IntoElement, Modifiers, MouseButton, ParentElement, Render, Styled, Window, point, px,
};

struct Volume {
    value: f64,
    axis: Axis,
    disabled: bool,
    updates: usize,
}

impl Volume {
    fn new(axis: Axis) -> Self {
        Self {
            value: 50.,
            axis,
            disabled: false,
            updates: 0,
        }
    }
}

impl Render for Volume {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let slider = Slider::new("volume")
            .accessibility_label("Volume")
            .axis(self.axis)
            .value(self.value)
            .disabled(self.disabled)
            .on_change(cx.listener(|this, &v, _, cx| {
                this.value = v;
                this.updates += 1;
                cx.notify();
            }));
        match self.axis {
            Axis::Horizontal => slider.w(px(212.)),
            Axis::Vertical => slider.h(px(212.)),
        }
    }
}

#[test]
fn painted_thumb_and_input_share_the_track_even_when_dragging_outside() {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Volume::new(axis));
        let at = |p: f32| {
            point(px(15.), px(15.)).apply_along(axis, |_| px(if axis == Axis::Horizontal { p } else { 212. - p }))
        };
        let mods = Modifiers::default();
        let check = |cx: &mut gpui::VisualTestContext, v: f32| {
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                assert_eq!(view.read(cx).value, f64::from(v));
                let quads = w.painted_quads();
                let color = cx
                    .theme()
                    .primary
                    .opacity(if view.read(cx).disabled { 0.5 } else { 1. });
                let thumb = quads
                    .iter()
                    .find(|q| q.border_color == color && q.bounds.size.width.as_f32() / w.scale_factor() == 12.)
                    .unwrap();
                let center = thumb.bounds.map(|x| px(x.as_f32() / w.scale_factor())).center();
                assert_eq!(center.along(axis), at(6. + v * 2.).along(axis));
            })
        };
        check(cx, 50.);
        cx.simulate_mouse_down(at(111.), MouseButton::Left, mods);
        check(cx, 50.);
        drag_before_draw(cx, &[at(161.), at(161.), at(111.)]);
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).value, 50.);
            assert_eq!(view.read(cx).updates, 2);
        });
        for (p, value) in [(161., 75.), (-24., 0.), (260., 100.)] {
            cx.simulate_mouse_move(at(p), Some(MouseButton::Left), mods);
            check(cx, value);
        }
        cx.simulate_mouse_up(at(260.), MouseButton::Left, mods);
        cx.simulate_click(at(56.), mods);
        check(cx, 25.);
        cx.simulate_mouse_down(at(56.), MouseButton::Left, mods);
        cx.simulate_event(gpui::MouseExitEvent::default());
        cx.simulate_mouse_move(at(150.), Some(MouseButton::Left), mods);
        check(cx, 25.);
        cx.simulate_mouse_down(at(56.), MouseButton::Left, mods);
        for disabled in [true, false] {
            view.update(cx, |v, cx| {
                v.disabled = disabled;
                cx.notify();
            });
            check(cx, 25.);
        }
        cx.simulate_mouse_move(at(150.), Some(MouseButton::Left), mods);
        check(cx, 25.);
    }
}

#[test]
fn keys_and_accessible_values_match_and_do_not_repeat_boundaries() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Volume::new(Axis::Vertical));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    for (key, expected) in [
        ("up", 51.),
        ("left", 50.),
        ("pageup", 60.),
        ("pagedown", 50.),
        ("end", 100.),
        ("right", 100.),
        ("home", 0.),
        ("down", 0.),
        ("ctrl-up", 0.),
    ] {
        press(cx, key);
        cx.update(|w, cx| {
            assert_eq!(view.read(cx).value, expected);
            let tree = accessibility_nodes(w);
            let info = tree
                .values()
                .map(|n| &n["aria"])
                .find(|a| a["role"] == "Slider")
                .unwrap();
            assert_eq!(info["label"], "Volume");
            assert_eq!(info["orientation"], "Vertical");
            assert_eq!(info["numeric_value"], expected);
            assert_eq!(info["numeric_value_step"], 1.);
            assert_eq!(info["min_numeric_value"], 0.);
            assert_eq!(info["max_numeric_value"], 100.);
            let actions = info["on_action"].as_array().unwrap();
            for name in ["Increment", "Decrement", "SetValue"] {
                assert!(actions.iter().any(|action| action == name));
            }
        });
    }
    cx.update(|_, cx| assert_eq!(view.read(cx).updates, 6));
}

#[test]
fn disabled_and_degenerate_ranges_expose_no_value_actions() {
    struct Fields;
    impl Render for Fields {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Field::new()
                .label("Zoom")
                .child(
                    Slider::new("zoom")
                        .range(0.5..=2.)
                        .step(0.1)
                        .value(1.)
                        .disabled(true)
                        .on_change(|_, _, _| panic!()),
                )
                .child(Slider::new("same").range(1.0..=1.).on_change(|_, _, _| panic!()))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Fields);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let tree = accessibility_nodes(w);
        let sliders: Vec<_> = tree
            .values()
            .map(|n| &n["aria"])
            .filter(|a| a["role"] == "Slider")
            .collect();
        assert_eq!(sliders.len(), 2);
        for info in sliders {
            assert_eq!(info["label"], "Zoom");
            assert!(info["on_action"].is_null());
        }
    });
}

struct Interval {
    values: [f64; 2],
    commits: Vec<[f64; 2]>,
    reversed: bool,
}

impl Render for Interval {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Slider::between("interval", self.values)
            .w(px(212.))
            .reversed(self.reversed)
            .accessibility_label("Limits")
            .on_change(cx.listener(|this, &v, _, cx| {
                this.values = v;
                cx.notify();
            }))
            .on_commit(|_, _, _| panic!("replaced commit handler ran"))
            .on_commit(cx.listener(|this, &v, _, _| this.commits.push(v)))
    }
}

#[test]
fn range_thumbs_have_independent_focus_and_stop_at_their_neighbor() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Interval {
        values: [25., 75.],
        commits: vec![],
        reversed: true,
    });
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        let thumbs = nodes
            .values()
            .map(|n| &n["aria"])
            .filter(|a| a["role"] == "Slider")
            .collect::<Vec<_>>();
        assert_eq!(thumbs.len(), 2);
        assert_ne!(thumbs[0]["label"], thumbs[1]["label"]);
        assert!(
            thumbs
                .iter()
                .any(|t| t["numeric_value"] == 25. && t["max_numeric_value"] == 75.)
        );
        assert!(
            thumbs
                .iter()
                .any(|t| t["numeric_value"] == 75. && t["min_numeric_value"] == 25.)
        );
        w.focus_next(cx);
    });
    press(cx, "left");
    press(cx, "end");
    press(cx, "end");
    cx.update(|w, cx| w.focus_next(cx));
    press(cx, "left");
    cx.update(|_, cx| assert_eq!(view.read(cx).commits, [[26., 75.], [75., 75.], [75., 76.]]));
}

#[test]
fn touch_and_mouse_keep_the_grabbed_thumb_and_only_finish_once() {
    use gpui::{TouchEvent, TouchId, TouchPhase};
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Interval {
        values: [25., 75.],
        commits: vec![],
        reversed: false,
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let at = |x| point(px(x), px(14.));
    for (id, phase, x) in [
        (1, TouchPhase::Started, 56.),
        (1, TouchPhase::Moved, 106.),
        (1, TouchPhase::Ended, 118.),
        (2, TouchPhase::Started, 156.),
        (2, TouchPhase::Moved, 186.),
        (2, TouchPhase::Cancelled, 186.),
    ] {
        cx.simulate_event(TouchEvent {
            id: TouchId(id),
            phase,
            position: at(x),
            ..Default::default()
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }
    cx.update(|_, cx| assert_eq!(view.read(cx).commits, [[56., 75.]]));
    let mods = Modifiers::default();
    cx.simulate_mouse_down(at(118.), MouseButton::Left, mods);
    cx.simulate_mouse_move(at(250.), Some(MouseButton::Left), mods);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_mouse_up(at(250.), MouseButton::Left, mods);
    cx.update(|_, cx| assert_eq!(view.read(cx).commits, [[56., 75.], [90., 90.]]));
}

#[test]
fn coincident_thumbs_follow_the_initial_direction_and_stay_locked_until_release() {
    for reversed in [false, true] {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Interval {
            values: [50., 50.],
            commits: vec![],
            reversed,
        });
        let at = |x: f32| point(px(if reversed { 212. - x } else { x }), px(14.));
        let mods = Modifiers::default();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_mouse_down(at(106.), MouseButton::Left, mods);
        for (x, expected) in [(156., [50., 75.]), (56., [50., 50.])] {
            cx.simulate_mouse_move(at(x), Some(MouseButton::Left), mods);
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                assert_eq!(view.read(cx).values, expected);
            });
        }
        cx.simulate_mouse_up(at(56.), MouseButton::Left, mods);
        cx.simulate_mouse_down(at(106.), MouseButton::Left, mods);
        // The platform may coalesce the final movement into the release.
        cx.simulate_mouse_up(at(56.), MouseButton::Left, mods);
        cx.update(|_, cx| assert_eq!(view.read(cx).commits, [[50., 50.], [25., 50.]]));
    }
}

#[test]
fn one_decimal_step_commits_once_and_mouse_exit_cancels_release() {
    struct Zoom {
        value: f64,
        commits: Vec<f64>,
    }
    impl Render for Zoom {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Slider::new("zoom")
                .w(px(212.))
                .range(1.0..=1.1)
                .step(0.1)
                .value(self.value)
                .on_change(cx.listener(|this, &v, _, cx| {
                    this.value = v;
                    cx.notify();
                }))
                .on_commit(|_, _, _| panic!("replaced commit handler ran"))
                .on_commit(cx.listener(|this, &v, _, _| this.commits.push(v)))
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Zoom {
        value: 1.1,
        commits: vec![],
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    press(cx, "left");
    press(cx, "left");
    let at = point(px(206.), px(14.));
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.simulate_event(gpui::MouseExitEvent::default());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).commits, [1.]);
        assert_eq!(view.read(cx).value, 1.1);
    });
}
