use super::*;

struct Instructions(Option<&'static str>);

impl Render for Instructions {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(
                Typography::body("安装依赖")
                    .selectable(true)
                    .text_size(TEST_FONT_SIZE)
                    .line_height(px(20.)),
            )
            .child(Typography::body("Do not copy").line_height(px(20.)))
            .children(self.0.map(|code| {
                div().id("command").child(
                    Typography::code(code)
                        .selectable(true)
                        .text_size(TEST_FONT_SIZE)
                        .line_height(px(20.)),
                )
            }))
            .child(
                Typography::body("等待编译完成")
                    .selectable(true)
                    .text_size(TEST_FONT_SIZE)
                    .line_height(px(20.)),
            )
            .children(crate::menu::context_menus(w, cx))
    }
}

#[test]
fn one_drag_copies_only_selectable_blocks_in_reading_order_in_both_directions() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Instructions(Some("cargo build")));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        for text in ["安装依赖", "cargo build", "等待编译完成"] {
            assert_eq!(nodes.values().filter(|n| n["aria"]["value"] == text).count(), 1);
        }
    });
    let start = point(px(12.), px(10.));
    let end = point(px(24.), px(70.));
    for (from, to) in [(start, end), (end, start)] {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        assert_copy(cx, "依赖\ncargo build\n等待编译");
        cx.update(|w, cx| {
            let selection: Background = cx.theme().text_selection.into();
            assert_eq!(
                w.painted_quads().iter().filter(|q| q.background == selection).count(),
                3
            );
        });
        press(cx, "escape");
        assert_copy(cx, "untouched");
    }
}

#[test]
fn cross_block_copy_preserves_blank_lines_between_paragraphs() {
    struct Page;
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .text_size(TEST_FONT_SIZE)
                .line_height(px(20.))
                .child(selectable_text("first", "one"))
                .child(div().h(px(20.)).child(selectable_text("blank", "")))
                .child(selectable_text("last", "two"))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Page);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let start = point(px(1.), px(10.));
    let end = point(px(18.), px(50.));
    for (from, to) in [(start, end), (end, start)] {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        assert_copy(cx, "one\n\ntwo");
    }
}

#[test]
fn cross_block_highlight_clears_in_cached_siblings_after_text_changes() {
    use gpui::{AppContext as _, Entity, StyleRefinement};

    struct First;
    impl Render for First {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(selectable_text("first", "one"))
        }
    }
    struct Page(Entity<First>, &'static str);
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .text_size(TEST_FONT_SIZE)
                .line_height(px(20.))
                .child(self.0.clone().cached(StyleRefinement::default().w(px(120.)).h(px(20.))))
                .child(selectable_text("last", self.1))
        }
    }
    let mut app = themed_app();
    let (page, cx) = app.add_window_view(|_, cx| Page(cx.new(|_| First), "two"));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_mouse_down(point(px(1.), px(10.)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(point(px(18.), px(30.)), MouseButton::Left, Modifiers::default());
    assert_copy(cx, "one\ntwo");
    let highlights = |cx: &mut VisualTestContext| {
        cx.update(|w, cx| {
            let selection: Background = cx.theme().text_selection.into();
            w.painted_quads().iter().filter(|q| q.background == selection).count()
        })
    };
    assert_eq!(highlights(cx), 2);
    page.update(cx, |page, cx| {
        page.1 = "three";
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(highlights(cx), 0);
    assert_copy(cx, "untouched");
}

#[test]
fn a_drag_can_shrink_back_to_its_original_block_or_finish_before_repaint() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Instructions(Some("cargo build")));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let start = point(px(6.), px(10.));
    let end = point(px(24.), px(70.));
    let left = MouseButton::Left;
    let modifiers = Modifiers::default();
    cx.simulate_mouse_down(start, left, modifiers);
    cx.simulate_mouse_move(end, left, modifiers);
    cx.simulate_mouse_move(point(px(34.), px(50.)), left, modifiers);
    cx.simulate_mouse_up(point(px(34.), px(50.)), left, modifiers);
    assert_copy(cx, "装依赖\ncargo");

    cx.simulate_mouse_down(start, left, modifiers);
    cx.simulate_mouse_move(end, left, modifiers);
    cx.simulate_mouse_up(point(px(18.), px(10.)), left, modifiers);
    assert_copy(cx, "装依");

    cx.update(|w, cx| {
        w.dispatch_event(
            gpui::PlatformInput::MouseDown(MouseDownEvent {
                button: left,
                position: start,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
        w.dispatch_event(
            gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
                button: left,
                position: end,
                ..Default::default()
            }),
            cx,
        );
        w.focused(cx)
            .unwrap()
            .dispatch_action(&treen_base::input::ClipboardAction::Copy, w, cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some("装依赖\ncargo build\n等待编译")
        );
    });
}

#[test]
fn a_menu_in_the_middle_copies_the_full_selection_and_replaced_text_cancels_it() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Instructions(Some("cargo build")));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let modifiers = Modifiers::default();
    let middle = point(px(10.), px(50.));
    for replacement in [Some("cargo check"), None] {
        cx.simulate_mouse_down(point(px(1.), px(10.)), MouseButton::Left, modifiers);
        cx.simulate_mouse_up(point(px(36.), px(70.)), MouseButton::Left, modifiers);
        cx.write_to_clipboard(ClipboardItem::new_string("untouched".into()));
        cx.simulate_mouse_down(middle, MouseButton::Right, modifiers);
        cx.simulate_mouse_up(middle, MouseButton::Right, modifiers);
        if replacement.is_some() {
            press(cx, "down");
            press(cx, "enter");
        } else {
            // Click Copy in the first menu row.
            cx.simulate_click(middle + point(px(30.), px(18.)), modifiers);
        }
        let code = view.read_with(cx, |v, _| v.0.unwrap());
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().unwrap(),
            format!("安装依赖\n{code}\n等待编译完成")
        );
        view.update(cx, |v, cx| {
            v.0 = replacement;
            cx.notify();
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        assert_copy(cx, "untouched");
    }
}

#[test]
fn removing_a_selected_block_clears_the_highlight_and_copy_on_the_remaining_blocks() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Instructions(Some("cargo build")));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let left = MouseButton::Left;
    let modifiers = Modifiers::default();
    cx.simulate_mouse_down(point(px(1.), px(10.)), left, modifiers);
    cx.simulate_mouse_up(point(px(36.), px(70.)), left, modifiers);
    assert_copy(cx, "安装依赖\ncargo build\n等待编译完成");
    view.update(cx, |v, cx| {
        v.0 = None;
        cx.notify();
    });
    // GPUI releases the elements of the outgoing frame on its next update.
    cx.update(|_, _| {});
    cx.update(|w, cx| {
        let selection: Background = cx.theme().text_selection.into();
        assert!(!w.painted_quads().iter().any(|q| q.background == selection));
    });
    assert_copy(cx, "untouched");
}

#[test]
fn inline_blocks_share_a_drag_but_select_all_and_keyboard_focus_stay_local() {
    struct Row;
    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .text_size(TEST_FONT_SIZE)
                .line_height(px(20.))
                .child(selectable_text("begin", "alpha"))
                .child(selectable_text("end", "beta"))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Row);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    for tab in [false, true] {
        cx.simulate_mouse_down(point(px(18.), px(10.)), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(point(px(42.), px(10.)), MouseButton::Left, Modifiers::default());
        assert_copy(cx, "ha\nbe");
        if tab {
            cx.update(|w, cx| {
                let focus = w.focused(cx).unwrap();
                w.focus_next(cx);
                assert!(!focus.is_focused(w));
                w.draw(cx).clear(cx);
            });
            assert_copy(cx, "untouched");
        } else {
            cx.dispatch_action(treen_base::input::ClipboardAction::SelectAll);
            assert_copy(cx, "alpha");
        }
    }
}

struct Words;
impl Render for Words {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_size(TEST_FONT_SIZE)
            .line_height(px(20.))
            .child(selectable_text("first", "one two three"))
            .child(selectable_text("second", "four five six"))
            .child(selectable_text("last", "seven eight nine"))
    }
}

#[test]
fn repeated_click_drags_extend_by_whole_words_and_lines_across_blocks_in_both_directions() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Words);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let left = MouseButton::Left;
    let modifiers = Modifiers::default();
    let start = point(px(33.), px(30.));
    for (click_count, right, leftward, next, previous, original) in [
        (
            2,
            "five six",
            "four five",
            "five six\nseven eight",
            "two three\nfour five",
            "five",
        ),
        (
            3,
            "four five six",
            "four five six",
            "four five six\nseven eight nine",
            "one two three\nfour five six",
            "four five six",
        ),
    ] {
        cx.simulate_event(MouseDownEvent {
            button: left,
            position: start,
            click_count,
            ..Default::default()
        });
        for (x, y, expected) in [
            (65., 30., right),
            (7., 30., leftward),
            (42., 50., next),
            (30., 10., previous),
            (34., 30., original),
        ] {
            cx.simulate_mouse_move(point(px(x), px(y)), left, modifiers);
            assert_copy(cx, expected);
        }
        cx.simulate_mouse_up(start, left, modifiers);
        assert_copy(cx, original);
    }
}

#[test]
fn shift_click_uses_the_original_anchor_even_when_crossing_it_or_changing_blocks() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Words);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let left = MouseButton::Left;
    let modifiers = Modifiers {
        shift: true,
        ..Default::default()
    };
    for (count, forward, reverse, local) in [
        (1, "ive six\nseven e", "wo three\nfour f", "ive s"),
        (2, "five six\nseven eight", "two three\nfour five", "five six"),
        (
            3,
            "four five six\nseven eight nine",
            "one two three\nfour five six",
            "four five six",
        ),
    ] {
        click_text(cx, 36., 30., count);
        for (x, y, expected) in [(42., 50., forward), (30., 10., reverse), (66., 30., local)] {
            let to = point(px(x), px(y));
            cx.simulate_mouse_down(to, left, modifiers);
            cx.simulate_mouse_up(to, left, modifiers);
            assert_copy(cx, expected);
        }
    }
}

#[test]
fn double_click_past_the_last_glyph_selects_the_final_word() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Words);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    click_text(cx, 110., 10., 2);
    assert_copy(cx, "three");
}

#[test]
fn a_cached_view_keeps_its_drag_listeners_when_the_preceding_label_disappears() {
    use gpui::{AppContext as _, Entity, MouseUpEvent, PlatformInput, StyleRefinement};
    use std::{cell::Cell, rc::Rc};

    struct Cached(Rc<Cell<usize>>);
    impl Render for Cached {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.set(self.0.get() + 1);
            div()
                .text_size(TEST_FONT_SIZE)
                .line_height(px(20.))
                .child(selectable_text("cached", "alpha beta"))
        }
    }
    struct Page {
        other: bool,
        cached: Entity<Cached>,
    }
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .children(
                    self.other
                        .then(|| div().absolute().top(px(100.)).child(selectable_text("other", "other"))),
                )
                .child(
                    self.cached
                        .clone()
                        .cached(StyleRefinement::default().w(px(150.)).h(px(20.))),
                )
        }
    }
    let count = Rc::new(Cell::new(0));
    let mut app = themed_app();
    let (page, cx) = app.add_window_view(|_, cx| Page {
        other: true,
        cached: cx.new(|_| Cached(count.clone())),
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let initial = count.get();
    page.update(cx, |p, cx| {
        p.other = false;
        cx.notify();
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert_eq!(count.get(), initial);
        w.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: point(px(1.), px(10.)),
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
        w.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: point(px(30.), px(10.)),
                ..Default::default()
            }),
            cx,
        );
    });
    assert_copy(cx, "alpha");

    // The cached view must repaint on a selection change without a focus change.
    let after_drag = count.get();
    press(cx, "shift-right");
    assert!(count.get() > after_drag);
    assert_copy(cx, "alpha ");
    cx.update(|w, cx| {
        let highlight = w
            .painted_quads()
            .into_iter()
            .find(|q| q.background.as_solid() == Some(cx.theme().text_selection))
            .unwrap();
        assert_eq!(highlight.bounds.size.width.as_f32(), 36. * w.scale_factor());
    });
}
