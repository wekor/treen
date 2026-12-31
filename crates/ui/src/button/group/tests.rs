use super::{Button, ButtonGroup};
use crate::{
    ActiveTheme as _, DropdownMenu as _, IconName, LayoutDirection, Sizable as _, Size,
    tests::{accessibility_nodes, press, themed_app},
};
use gpui::{
    Axis, Context, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, Window,
    div, px,
};

#[test]
fn adjacent_buttons_keep_only_the_outer_corners_and_one_outline() {
    let left = [true, false, true, false];
    let right = [false, true, false, true];
    let top = [true, true, false, false];
    let bottom = [false, false, true, true];
    for (vertical, rtl, first_edge, last_edge) in [
        (false, false, right, left),
        (false, true, left, right),
        (true, false, bottom, top),
    ] {
        let mut first = Button::new("first").outline();
        let mut middle = Button::new("middle").outline();
        let mut last = Button::new("last").outline();
        super::join(&mut first, &mut middle, vertical, rtl);
        super::join(&mut middle, &mut last, vertical, rtl);
        let corners = |button: &mut Button| {
            let r = &button.style().corner_radii;
            [r.top_left, r.top_right, r.bottom_left, r.bottom_right].map(|r| r == Some(px(0.).into()))
        };
        assert_eq!(corners(&mut middle), [true; 4]);
        assert_eq!(corners(&mut first), first_edge);
        assert_eq!(corners(&mut last), last_edge);
        for button in [&mut middle, &mut last] {
            let edges = &button.style().border_widths;
            assert_eq!(
                [edges.left, edges.right, edges.top, edges.bottom].map(|e| e == Some(px(0.).into())),
                [!vertical && !rtl, rtl, vertical, false],
            );
        }
    }
}

#[test]
fn empty_and_repeated_groups_do_not_share_button_focus() {
    struct Rows(Vec<usize>);
    impl Render for Rows {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(ButtonGroup::new().accessibility_label("Empty"))
                .children((0..2usize).map(|row| {
                    ButtonGroup::default().id(row).child(
                        Button::new("open")
                            .label("Open")
                            .on_click(cx.listener(move |this, _, _, _| this.0.push(row))),
                    )
                }))
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Rows(vec![]));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(!accessibility_nodes(w).values().any(|n| n["aria"]["label"] == "Empty"));
        w.focus_next(cx);
    });
    press(cx, "enter");
    cx.update(|w, cx| w.focus_next(cx));
    press(cx, "enter");
    cx.update(|_, cx| assert_eq!(view.read(cx).0, [0, 1]));
}

struct Actions {
    axis: Axis,
    clicks: Vec<&'static str>,
}

impl Render for Actions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let buttons = ["First", "Disabled", "Last"].map(|id| {
            Button::new(id)
                .icon(IconName::Plus)
                .accessibility_label(id)
                .debug_selector(move || id.into())
                .disabled(id == "Disabled")
                .on_click(cx.listener(move |this, _, _, _| this.clicks.push(id)))
        });
        div().flex().items_start().child(
            ButtonGroup::new()
                .accessibility_label("Actions")
                .children(buttons)
                .outline()
                .axis(self.axis)
                .small(),
        )
    }
}

#[test]
fn layout_follows_direction_and_vertical_buttons_share_a_width() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Actions {
        axis: Axis::Horizontal,
        clicks: vec![],
    });
    for (axis, rtl) in [
        (Axis::Horizontal, false),
        (Axis::Horizontal, true),
        (Axis::Vertical, true),
    ] {
        let height = cx.update(|w, cx| {
            if rtl {
                LayoutDirection::Rtl.set_global(cx);
            }
            view.update(cx, |this, cx| {
                this.axis = axis;
                cx.notify();
            });
            w.refresh();
            w.draw(cx).clear(cx);
            Size::Small.control_height(cx.theme())
        });
        let [first, middle, last] = ["First", "Disabled", "Last"].map(|s| cx.debug_bounds(s).unwrap());
        assert_eq!(first.size.height, height);
        assert_eq!(
            first.size.width, height,
            "icon-only buttons should stay square on {axis:?}"
        );
        assert_eq!(middle.size, first.size);
        assert_eq!(last.size, first.size);
        if axis == Axis::Vertical {
            assert_eq!(first.bottom(), middle.top());
            assert_eq!(middle.bottom(), last.top());
        } else {
            let (left, right) = if rtl { (last, first) } else { (first, last) };
            assert_eq!(left.right(), middle.left());
            assert_eq!(middle.right(), right.left());
        }
    }
}

#[test]
fn vertical_group_stretches_icons_and_menu_triggers_to_the_label_width() {
    struct Column;
    impl Render for Column {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().items_start().child(
                ButtonGroup::new()
                    .axis(Axis::Vertical)
                    .outline()
                    .child(Button::new("add").icon(IconName::Plus).debug_selector(|| "add".into()))
                    .child(
                        Button::new("zoom")
                            .label("100%")
                            .w(px(84.))
                            .debug_selector(|| "zoom".into()),
                    )
                    .child(
                        Button::new("more")
                            .icon(IconName::ChevronDown)
                            .debug_selector(|| "more".into())
                            .dropdown_menu(|menu, _, _| menu),
                    ),
            )
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Column);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let [add, zoom, more] = ["add", "zoom", "more"].map(|s| cx.debug_bounds(s).unwrap());
    assert_eq!(zoom.size.width, px(84.));
    assert_eq!(add.size, zoom.size);
    assert_eq!(more.size, zoom.size);
    assert_eq!(add.bottom(), zoom.top());
    assert_eq!(zoom.bottom(), more.top());
}

#[test]
fn the_group_names_its_buttons_without_adding_a_tab_stop_or_stealing_clicks() {
    let app = themed_app();
    let window = app.update(|cx| {
        cx.open_window(
            gpui::WindowOptions::default(),
            crate::init(|_, _| Actions {
                axis: Axis::Horizontal,
                clicks: vec![],
            }),
        )
    });
    let window = app.foreground_executor().block_test(window).unwrap();
    let view = window.read_with(&app, |root, _| root.content().clone()).unwrap();
    let cx = &mut gpui::VisualTestContext::from_window(window.into(), &app);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        let group = nodes
            .values()
            .find(|n| n["aria"]["role"] == "Group" && n["aria"]["label"] == "Actions")
            .unwrap();
        let children = group["children"].as_array().unwrap();
        let names = children
            .iter()
            .map(|id| {
                let aria = &nodes[id.as_str().unwrap()]["aria"];
                assert_eq!(aria["role"], "Button");
                aria["label"].as_str().unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(names, ["First", "Disabled", "Last"]);
        w.blur(cx);
        w.focus_next(cx);
    });
    press(cx, "enter");
    press(cx, "tab");
    cx.update(|w, cx| assert!(w.painted_quads().iter().any(|q| q.border_color == cx.theme().ring)));
    press(cx, "space");
    press(cx, "shift-tab");
    press(cx, "enter");
    for id in ["Disabled", "Last"] {
        let at = cx.debug_bounds(id).unwrap().center();
        cx.simulate_click(at, Modifiers::default());
    }
    cx.update(|_, cx| assert_eq!(view.read(cx).clicks, ["First", "Last", "First", "Last"]));
}
