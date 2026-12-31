//! Exercise the window integration, including hit testing during cached replay.

use crate::{
    ActiveTheme as _, Button, Checkbox, Radio, Switch, TooltipDefaults,
    tests::{accessibility_nodes, dispatch_swipe, press, themed_app},
};
use gpui::{
    Anchor, AppContext as _, Background, Bounds, Context, Entity, InteractiveElement as _, IntoElement, LongPressEvent,
    Modifiers, ParentElement as _, Pixels, Point, Render, StyleRefinement, Styled as _, TestAppContext, TouchPhase,
    VisualTestContext, Window, WindowOptions, div, point, prelude::FluentBuilder as _, px,
};
use std::time::Duration;

#[derive(Default)]
struct Controls {
    remove: bool,
    covered: bool,
    cached: bool,
    immediate: bool,
}

struct Actions(Anchor);

impl Render for Actions {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().child(
            Button::new("first")
                .outline()
                .label("Open")
                .tooltip("Explore")
                .tooltip_placement(self.0)
                .debug_selector(|| "first".into()),
        )
    }
}

struct Page {
    controls: Controls,
    actions: Entity<Actions>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = div()
            .flex()
            .gap_2()
            .items_center()
            .when(!self.controls.remove, |row| {
                if self.controls.cached {
                    row.child(
                        self.actions
                            .clone()
                            .cached(StyleRefinement::default().w(px(76.)).h(px(32.))),
                    )
                } else {
                    row.child(self.actions.clone())
                }
            })
            .child(
                div().debug_selector(|| "saved".into()).child(
                    Checkbox::new("saved")
                        .label("Save")
                        .tooltip("Save a copy")
                        .when(self.controls.immediate, |c| c.tooltip_show_delay(Duration::ZERO)),
                ),
            )
            .child(
                div().debug_selector(|| "format".into()).child(
                    Radio::new("format")
                        .label("JPEG")
                        .tooltip("Smaller file")
                        .when(self.controls.immediate, |c| c.tooltip_show_delay(Duration::ZERO)),
                ),
            )
            .child(
                div().debug_selector(|| "sync".into()).child(
                    Switch::new("sync")
                        .label("Sync")
                        .tooltip("Sync to disk")
                        .when(self.controls.immediate, |c| c.tooltip_show_delay(Duration::ZERO)),
                ),
            );
        div()
            .size_full()
            .flex()
            .justify_center()
            .items_center()
            .child(row)
            .when(self.controls.covered, |p| p.child(div().absolute().inset_0().occlude()))
    }
}

fn open(app: &TestAppContext, cached: bool) -> (Entity<Page>, VisualTestContext) {
    let window = app.update(|cx| {
        cx.open_window(
            WindowOptions::default(),
            crate::init(move |_, cx| Page {
                controls: Controls {
                    cached,
                    ..Default::default()
                },
                actions: cx.new(|_| Actions(Anchor::TopCenter)),
            }),
        )
    });
    let window = app.foreground_executor().block_test(window).unwrap();
    let view = window.read_with(app, |root, _| root.content().clone()).unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), app);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
    });
    (view, cx)
}

fn hint(cx: &mut VisualTestContext) -> Option<String> {
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        let mut tips = nodes.values().filter(|v| v["aria"]["role"] == "Tooltip");
        let label = tips.next().map(|v| v["aria"]["label"].as_str().unwrap().to_owned());
        assert!(tips.next().is_none());
        label
    })
}

fn hover(cx: &mut VisualTestContext, p: Point<Pixels>, ms: u64) {
    cx.simulate_mouse_move(p, None, Modifiers::default());
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
}

fn bubble(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.run_until_parked();
    cx.update(|w, cx| {
        let color: Background = cx.theme().foreground.into();
        w.painted_quads()
            .into_iter()
            .find(|q| q.background == color)
            .map(|q| q.bounds.map(|p| px(p.as_f32() / w.scale_factor())))
    })
}

#[test]
fn escape_click_scroll_and_touch_dismiss_the_pointer_hint() {
    let app = themed_app();
    let (_view, mut cx) = open(&app, false);
    let p = cx.debug_bounds("first").unwrap().center();
    for action in ["escape", "click", "scroll"] {
        hover(&mut cx, p, 550);
        assert_eq!(hint(&mut cx).as_deref(), Some("Explore"));
        match action {
            "escape" => press(&mut cx, "escape"),
            "click" => cx.simulate_click(p, Modifiers::default()),
            _ => cx.update(|w, cx| dispatch_swipe(p, 0., -10., w, cx)),
        }
        assert_eq!(hint(&mut cx), None, "{action}");
        if action != "scroll" {
            hover(&mut cx, p + point(px(1.), px(0.)), 600);
            assert_eq!(hint(&mut cx), None, "{action}");
        }
        hover(&mut cx, Point::default(), 350);
    }
    hover(&mut cx, p, 20);
    for (phase, expected) in [(TouchPhase::Started, Some("Explore")), (TouchPhase::Ended, None)] {
        cx.simulate_event(LongPressEvent {
            phase,
            start_position: p,
            position: p,
        });
        assert_eq!(hint(&mut cx).as_deref(), expected);
    }
}

#[test]
fn cached_hints_follow_occlusion_and_disappear_when_the_trigger_is_removed() {
    for cached in [false, true] {
        let app = themed_app();
        let (view, mut cx) = open(&app, cached);
        let p = cx.debug_bounds("first").unwrap().center();
        hover(&mut cx, p, 550);
        assert!(bubble(&mut cx).is_some(), "cached={cached}");
        for covered in [true, false] {
            view.update(&mut cx, |v, cx| {
                v.controls.covered = covered;
                cx.notify();
            });
            assert_eq!(bubble(&mut cx).is_some(), !covered);
        }
        view.update(&mut cx, |v, cx| {
            v.controls.remove = true;
            cx.notify();
        });
        assert!(bubble(&mut cx).is_none());
        assert_eq!(hint(&mut cx), None);
    }
}

#[test]
fn position_is_relative_to_the_trigger_on_all_four_sides() {
    let app = themed_app();
    let (view, mut cx) = open(&app, false);
    let bounds = cx.debug_bounds("first").unwrap();
    hover(&mut cx, bounds.center(), 550);
    for side in [
        Anchor::TopCenter,
        Anchor::LeftCenter,
        Anchor::BottomCenter,
        Anchor::RightCenter,
    ] {
        view.update(&mut cx, |v, cx| {
            v.actions.update(cx, |actions, cx| {
                actions.0 = side;
                cx.notify();
            })
        });
        let b = bubble(&mut cx).unwrap();
        assert!(
            match side {
                Anchor::TopCenter => b.bottom() <= bounds.top(),
                Anchor::LeftCenter => b.right() <= bounds.left(),
                Anchor::BottomCenter => b.top() >= bounds.bottom(),
                Anchor::RightCenter => b.left() >= bounds.right(),
                _ => unreachable!(),
            },
            "{side:?}: {b:?} vs {bounds:?}"
        );
    }
}

#[test]
fn focus_visits_each_control_once_and_one_window_cannot_warm_another() {
    let app = themed_app();
    let (_first, mut one) = open(&app, false);
    let (_second, mut two) = open(&app, false);
    let p = one.debug_bounds("first").unwrap().center();
    hover(&mut one, p, 550);
    assert_eq!(hint(&mut one).as_deref(), Some("Explore"));
    hover(&mut two, p, 20);
    assert_eq!(hint(&mut two), None);
    for expected in ["Explore", "Save a copy", "Smaller file", "Sync to disk"] {
        press(&mut one, "tab");
        assert_eq!(hint(&mut one).as_deref(), Some(expected));
    }
    press(&mut one, "escape");
    assert_eq!(hint(&mut one), None);
}

#[test]
fn a_warm_hint_switches_across_control_types_in_both_directions() {
    let app = themed_app();
    let (_view, mut cx) = open(&app, false);
    for (id, label, ms) in [
        ("first", "Explore", 550),
        ("saved", "Save a copy", 16),
        ("format", "Smaller file", 16),
        ("sync", "Sync to disk", 16),
        ("saved", "Save a copy", 16),
        ("first", "Explore", 16),
    ] {
        let p = cx.debug_bounds(id).unwrap().center();
        hover(&mut cx, p, ms);
        assert_eq!(hint(&mut cx).as_deref(), Some(label));
    }
}

#[test]
fn open_windows_read_new_defaults_and_controls_can_override_them() {
    let app = themed_app();
    let (view, mut cx) = open(&app, false);
    let p = cx.debug_bounds("first").unwrap().center();
    cx.update(|_, cx| {
        cx.set_reduce_motion(false);
        cx.set_global(TooltipDefaults {
            show_delay: Duration::from_millis(180),
            grace_period: Duration::ZERO,
            move_transition: false,
        });
    });
    hover(&mut cx, p, 100);
    assert_eq!(hint(&mut cx), None);
    hover(&mut cx, p, 100);
    assert_eq!(hint(&mut cx).as_deref(), Some("Explore"));
    let next = cx.debug_bounds("sync").unwrap().center();
    hover(&mut cx, next, 16);
    assert_eq!(hint(&mut cx), None);
    hover(&mut cx, next, 180);
    assert_eq!(hint(&mut cx).as_deref(), Some("Sync to disk"));
    view.update(&mut cx, |v, cx| {
        v.controls.immediate = true;
        cx.notify();
    });
    hover(&mut cx, Point::default(), 16);
    for (id, label) in [
        ("saved", "Save a copy"),
        ("format", "Smaller file"),
        ("sync", "Sync to disk"),
    ] {
        let at = cx.debug_bounds(id).unwrap().center();
        hover(&mut cx, at, 16);
        assert_eq!(hint(&mut cx).as_deref(), Some(label));
    }
}

#[test]
fn removing_a_pending_trigger_cannot_warm_its_replacement() {
    let app = themed_app();
    let (view, mut cx) = open(&app, false);
    let p = cx.debug_bounds("first").unwrap().center();
    hover(&mut cx, p, 400);
    view.update(&mut cx, |v, cx| {
        v.controls.remove = true;
        cx.notify();
    });
    cx.run_until_parked();
    let next = cx.debug_bounds("saved").unwrap().center();
    hover(&mut cx, next, 200);
    assert_eq!(hint(&mut cx), None);
    hover(&mut cx, next, 350);
    assert_eq!(hint(&mut cx).as_deref(), Some("Save a copy"));
}

#[test]
fn nested_hints_follow_the_innermost_control_and_refresh_when_its_key_changes() {
    struct Row {
        label: &'static str,
        moves: usize,
    }
    impl Render for Row {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let label = self.label;
            crate::Pressable::new("row")
                .size(px(160.))
                .p_4()
                .on_mouse_move(cx.listener(|row, _, _, _| row.moves += 1))
                .tooltip_with_key("row", |w, cx| crate::Tooltip::new("Row").build(w, cx))
                .child(
                    crate::Pressable::new("action")
                        .size(px(48.))
                        .debug_selector(|| "action".into())
                        .tooltip_with_key(label, move |w, cx| crate::Tooltip::new(label).build(w, cx)),
                )
        }
    }

    let app = themed_app();
    let window = app.update(|cx| {
        cx.open_window(
            WindowOptions::default(),
            crate::init(|_, _| Row {
                label: "Save",
                moves: 0,
            }),
        )
    });
    let window = app.foreground_executor().block_test(window).unwrap();
    let view = window.read_with(&app, |root, _| root.content().clone()).unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), &app);
    cx.simulate_accessibility_activation();
    assert_eq!(hint(&mut cx), None);
    let at = cx.debug_bounds("action").unwrap().center();
    hover(&mut cx, at, 550);
    assert_eq!(hint(&mut cx).as_deref(), Some("Save"));
    view.update(&mut cx, |row, cx| {
        assert!(row.moves > 0, "the row still receives pointer events");
        row.label = "Saved";
        cx.notify();
    });
    assert_eq!(hint(&mut cx).as_deref(), Some("Saved"));
    hover(&mut cx, at + point(px(70.), px(0.)), 16);
    assert_eq!(hint(&mut cx).as_deref(), Some("Row"));
    hover(&mut cx, at, 16);
    assert_eq!(hint(&mut cx).as_deref(), Some("Saved"));
}

#[test]
fn custom_and_text_hints_share_the_delay_and_build_once_per_visit() {
    use crate::Tooltip;
    use gpui::StatefulInteractiveElement;
    use std::{cell::Cell, rc::Rc};

    struct Mixed(Rc<Cell<usize>>);

    impl Render for Mixed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Button::new("open")
                        .outline()
                        .label("Open")
                        .tooltip("Open file")
                        .debug_selector(|| "plain".into()),
                )
                .children(["Save", "Share"].map(|name| {
                    let visits = self.0.clone();
                    let button = Button::new(name)
                        .outline()
                        .label(name)
                        .debug_selector(move || name.into());
                    StatefulInteractiveElement::tooltip(button, move |w, cx| {
                        visits.set(visits.get() + 1);
                        Tooltip::new(name).description("Details").build(w, cx)
                    })
                    .tooltip_placement(Anchor::BottomCenter)
                    .tooltip_show_delay(Duration::from_millis(200))
                }))
        }
    }

    let app = themed_app();
    let visits = Rc::new(Cell::new(0));
    let counter = visits.clone();
    app.update(|cx| cx.set_reduce_motion(true));
    let window = app.update(|cx| cx.open_window(WindowOptions::default(), crate::init(move |_, _| Mixed(counter))));
    let window = app.foreground_executor().block_test(window).unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), &app);
    cx.simulate_accessibility_activation();
    assert_eq!(hint(&mut cx), None);
    let save = cx.debug_bounds("Save").unwrap().center();
    let share = cx.debug_bounds("Share").unwrap().center();
    let plain = cx.debug_bounds("plain").unwrap().center();
    hover(&mut cx, save, 150);
    assert_eq!(hint(&mut cx), None);
    assert_eq!(visits.get(), 0);
    hover(&mut cx, save, 60);
    assert_eq!(hint(&mut cx).as_deref(), Some("Save\nDetails"));
    assert!(bubble(&mut cx).unwrap().top() >= cx.debug_bounds("Save").unwrap().bottom());
    hover(&mut cx, save, 16);
    assert_eq!(hint(&mut cx).as_deref(), Some("Save\nDetails"));
    assert_eq!(visits.get(), 1);
    hover(&mut cx, share, 16);
    assert_eq!(hint(&mut cx).as_deref(), Some("Share\nDetails"));
    hover(&mut cx, plain, 16);
    assert_eq!(hint(&mut cx).as_deref(), Some("Open file"));
    hover(&mut cx, save, 16);
    assert_eq!(hint(&mut cx).as_deref(), Some("Save\nDetails"));
    assert_eq!(visits.get(), 3);
    press(&mut cx, "escape");
    assert_eq!(hint(&mut cx), None);
    press(&mut cx, "tab");
    press(&mut cx, "tab");
    assert_eq!(hint(&mut cx).as_deref(), Some("Save\nDetails"));
    press(&mut cx, "escape");
    assert_eq!(hint(&mut cx), None);
}
