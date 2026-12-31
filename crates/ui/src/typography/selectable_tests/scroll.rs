use super::*;

const LINES: [&str; 10] = [
    "开始",
    "one",
    "two",
    "three",
    "cargo build",
    "five",
    "six",
    "seven",
    "eight",
    "完成",
];

struct ScrollPage {
    scroll: gpui::ScrollHandle,
    single: bool,
}

impl Render for ScrollPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui::StatefulInteractiveElement as _;
        let viewport = div()
            .id("scroll")
            .w(px(150.))
            .h(px(80.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        let viewport = if self.single {
            viewport.child(
                Typography::body(LINES.join("\n"))
                    .selectable(true)
                    .text_size(TEST_FONT_SIZE)
                    .line_height(px(20.)),
            )
        } else {
            viewport.children(LINES.into_iter().enumerate().map(|(i, line)| {
                let text = gpui::text!(id = i, line);
                let label = if i == 4 {
                    Typography::code(text)
                } else {
                    Typography::body(text)
                };
                label.selectable(true).text_size(TEST_FONT_SIZE).line_height(px(20.))
            }))
        };
        div().pt(px(24.)).child(viewport)
    }
}

fn scroll_frame(cx: &mut VisualTestContext) -> usize {
    cx.executor().advance_clock(std::time::Duration::from_millis(16));
    cx.update(|w, cx| w.simulate_next_frame(cx))
}

#[test]
fn holding_at_either_edge_selects_scrolled_text_without_more_pointer_events() {
    for single in [true, false] {
        let mut app = themed_app();
        let scroll = gpui::ScrollHandle::new();
        let (_, cx) = app.add_window_view(|_, _| ScrollPage {
            scroll: scroll.clone(),
            single,
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.activate_window();
            w.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        assert_eq!(scroll.max_offset().y, px(120.));
        let top = point(px(1.), px(25.));
        let bottom = point(px(110.), px(103.));
        let left = MouseButton::Left;
        let modifiers = Modifiers::default();
        for (from, to, final_offset) in [(top, bottom, px(-120.)), (bottom, top, px(0.))] {
            cx.simulate_mouse_down(from, left, modifiers);
            cx.simulate_mouse_move(to, left, modifiers);
            for _ in 0..14 {
                scroll_frame(cx);
            }
            assert_eq!(scroll.offset().y, final_offset);
            assert_eq!(scroll_frame(cx), 0, "the last line should stop the frame loop");
            assert_copy(cx, &LINES.join("\n"));
            cx.simulate_mouse_up(to, left, modifiers);
            assert_copy(cx, &LINES.join("\n"));
        }
    }
}

#[test]
fn edge_scroll_coalesces_pointer_moves_and_stops_on_return_release_or_escape() {
    let mut app = themed_app();
    let scroll = gpui::ScrollHandle::new();
    let (_, cx) = app.add_window_view(|_, _| ScrollPage {
        scroll: scroll.clone(),
        single: false,
    });
    cx.update(|w, cx| {
        w.activate_window();
        w.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    let left = MouseButton::Left;
    let modifiers = Modifiers::default();
    let middle = point(px(1.), px(55.));
    let edge = point(px(96.), px(92.));
    let outside = point(px(170.), px(220.));
    cx.simulate_mouse_down(middle, left, modifiers);
    cx.simulate_mouse_move(middle, left, modifiers);
    assert_eq!(scroll_frame(cx), 0);
    for _ in 0..4 {
        cx.simulate_mouse_move(edge, left, modifiers);
    }
    assert_eq!(scroll_frame(cx), 1);
    let slow = -scroll.offset().y;
    assert!(slow > px(0.) && slow < px(20.));
    cx.simulate_mouse_move(outside, left, modifiers);
    assert_eq!(scroll_frame(cx), 1);
    assert!(-scroll.offset().y - slow > slow);
    let stopped = scroll.offset();
    cx.simulate_mouse_move(middle, left, modifiers);
    scroll_frame(cx);
    assert_eq!(scroll_frame(cx), 0);
    assert_eq!(scroll.offset(), stopped);
    cx.simulate_mouse_move(edge, left, modifiers);
    cx.simulate_mouse_up(edge, left, modifiers);
    scroll_frame(cx);
    assert_eq!(scroll.offset(), stopped);
    cx.simulate_mouse_down(middle, left, modifiers);
    cx.simulate_mouse_move(edge, left, modifiers);
    press(cx, "escape");
    scroll_frame(cx);
    assert_eq!(scroll.offset(), stopped);
    assert_copy(cx, "untouched");
}

#[test]
fn an_unscrollable_clip_stops_retrying_and_keeps_hidden_lines_out_of_the_selection() {
    struct Clip;
    impl Render for Clip {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(150.)).h(px(80.)).overflow_hidden().child(
                Typography::body(LINES.join("\n"))
                    .selectable(true)
                    .text_size(TEST_FONT_SIZE)
                    .line_height(px(20.)),
            )
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Clip);
    cx.update(|w, cx| {
        w.activate_window();
        w.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    let left = MouseButton::Left;
    let modifiers = Modifiers::default();
    let below = point(px(112.), px(200.));
    cx.simulate_mouse_down(point(px(1.), px(10.)), left, modifiers);
    cx.simulate_mouse_move(below, left, modifiers);
    assert_eq!(scroll_frame(cx), 1);
    for _ in 0..3 {
        scroll_frame(cx);
    }
    assert_eq!(scroll_frame(cx), 0);
    cx.simulate_mouse_up(below, left, modifiers);
    assert_copy(cx, &LINES[..4].join("\n"));
}

#[test]
fn an_interrupted_drag_stops_scrolling_and_keeps_its_last_selection() {
    for exit in [false, true] {
        let mut app = themed_app();
        let scroll = gpui::ScrollHandle::new();
        let (_, cx) = app.add_window_view(|_, _| ScrollPage {
            scroll: scroll.clone(),
            single: false,
        });
        cx.update(|w, cx| {
            w.activate_window();
            w.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        let top = point(px(1.), px(25.));
        let end = point(px(110.), px(103.));
        cx.simulate_mouse_down(top, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        scroll_frame(cx);
        let offset = scroll.offset();
        assert!(offset.y < px(0.));
        if exit {
            cx.simulate_event(gpui::MouseExitEvent {
                position: end,
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            });
        } else {
            cx.simulate_mouse_move(top, None, Modifiers::default());
        }
        for _ in 0..4 {
            scroll_frame(cx);
        }
        assert_eq!(scroll.offset(), offset);
        assert_eq!(scroll_frame(cx), 0);
        cx.simulate_mouse_move(top, MouseButton::Left, Modifiers::default());
        assert_copy(cx, &LINES[..4].join("\n"));
    }
}

#[test]
fn word_drags_keep_the_anchor_through_autoscroll_and_select_the_entire_last_word() {
    let mut app = themed_app();
    let scroll = gpui::ScrollHandle::new();
    let (_, cx) = app.add_window_view(|_, _| ScrollPage {
        scroll: scroll.clone(),
        single: false,
    });
    cx.update(|w, cx| {
        w.activate_window();
        w.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: point(px(7.), px(54.)),
        click_count: 2,
        ..Default::default()
    });
    let end = point(px(2.), px(103.));
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    for _ in 0..12 {
        scroll_frame(cx);
    }
    assert_eq!(scroll.offset().y, px(-120.));
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    assert_copy(cx, &LINES[1..].join("\n"));
}
