use super::{
    InputEvent, InputState, Number, Spin, TextareaState,
    buffer::{Buffer, Selection, Snapshot},
};
use gpui::{
    AppContext, Context, Entity, EntityInputHandler, InteractiveElement, IntoElement, ParentElement, Render, Role,
    ScrollHandle, StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window, div, point, px,
};
use std::{cell::RefCell, rc::Rc, time::Duration};

struct Field {
    input: Entity<InputState>,
    scroll: ScrollHandle,
    hidden: bool,
    renders: usize,
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        let colors = super::EditorStyle {
            placeholder: gpui::black(),
            selection: gpui::black(),
            caret: gpui::black(),
        };
        let viewport = div()
            .id("viewport")
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .w(px(160.))
            .h(px(40.))
            .child(super::editor(&self.input, Role::TextInput, None, false, colors, window, cx).h(px(32.)))
            .child(div().h(px(100.)));
        if self.hidden { viewport.invisible() } else { viewport }
    }
}

fn focused_field(app: &mut TestAppContext) -> (Entity<Field>, Entity<InputState>, &mut VisualTestContext) {
    let (view, cx) = app.add_window_view(|w, cx| Field {
        input: cx.new(|cx| InputState::new(w, cx)),
        scroll: ScrollHandle::new(),
        hidden: false,
        renders: 0,
    });
    cx.update(|w, _| w.activate_window());
    cx.run_until_parked();
    let field = cx.update(|w, cx| {
        let field = view.read(cx).input.clone();
        field.update(cx, |s, cx| s.focus(w, cx));
        field
    });
    cx.run_until_parked();
    (view, field, cx)
}

fn scroll_field(view: &Entity<Field>, cx: &mut VisualTestContext, y: f32) {
    view.update(cx, |v, cx| {
        v.scroll.set_offset(point(px(0.), px(-y)));
        cx.notify();
    });
    cx.run_until_parked();
}

fn tick(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(530));
    cx.run_until_parked();
}

fn assert_idle(view: &Entity<Field>, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let renders = cx.update(|_, cx| view.read(cx).renders);
    tick(cx);
    tick(cx);
    cx.update(|w, cx| {
        let view = view.read(cx);
        assert!(view.input.read(cx).focus.is_focused(w));
        assert_eq!(view.renders, renders);
    });
}

#[test]
fn caret_blinks_on_the_executor_clock_and_stays_visible_after_activity() {
    let mut app = TestAppContext::single();
    let (_, field, cx) = focused_field(&mut app);
    let visible_after = |cx: &mut VisualTestContext, ms| {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
        cx.update(|_, cx| field.read(cx).caret)
    };
    assert!(visible_after(cx, 529));
    assert!(!visible_after(cx, 1));
    assert!(!visible_after(cx, 100));
    cx.update(|w, cx| field.update(cx, |s, cx| s.replace_text_in_range(None, "a", w, cx)));
    assert!(visible_after(cx, 0));
    assert!(visible_after(cx, 430));
    assert!(!visible_after(cx, 530));
}

#[test]
fn clipped_editors_defer_text_layout_until_visible_or_focused() {
    let mut app = TestAppContext::single();
    let (view, field, cx) = focused_field(&mut app);
    cx.update(|w, cx| w.blur(cx));
    scroll_field(&view, cx, 60.);
    cx.update(|w, cx| field.update(cx, |s, cx| s.set_value("123", w, cx)));
    cx.run_until_parked();
    assert!(cx.update(|_, cx| field.read(cx).layout.is_none()));

    // Even one visible pixel needs a current layout for paint and hit testing.
    scroll_field(&view, cx, 31.);
    assert!(cx.update(|_, cx| field.read(cx).layout.is_some()));
    scroll_field(&view, cx, 60.);
    cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            s.set_value("456", w, cx);
            s.focus(w, cx);
        });
    });
    cx.run_until_parked();
    let caret = cx
        .update(|w, cx| field.update(cx, |s, cx| s.bounds_for_range(3..3, Default::default(), w, cx)))
        .unwrap();
    assert!(!caret.is_empty());
    assert!(caret.bottom() < px(0.));
}

#[test]
fn clipped_caret_stops_redrawing_without_losing_keyboard_input() {
    let mut app = TestAppContext::single();
    let (view, field, cx) = focused_field(&mut app);
    tick(cx);
    assert!(!cx.update(|_, cx| field.read(cx).caret));
    scroll_field(&view, cx, 60.);
    assert_idle(&view, cx);
    scroll_field(&view, cx, 0.);
    assert!(cx.update(|_, cx| field.read(cx).caret));
    tick(cx);
    assert!(!cx.update(|_, cx| field.read(cx).caret));
    scroll_field(&view, cx, 60.);
    cx.simulate_input("a");
    assert_eq!(cx.update(|_, cx| field.read(cx).value()), "a");
}

#[test]
fn vertical_navigation_follows_the_caret_after_scrolling_it_out_of_view() {
    use gpui::{Modifiers, ScrollDelta, ScrollEvent, TouchPhase};

    struct Area(Entity<TextareaState>);
    impl Render for Area {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let colors = super::EditorStyle {
                placeholder: gpui::black(),
                selection: gpui::black(),
                caret: gpui::black(),
            };
            super::editor(&self.0, Role::MultilineTextInput, None, false, colors, w, cx)
                .w(px(170.))
                .h(px(70.))
        }
    }

    let mut app = TestAppContext::single();
    app.update(crate::bind_keys);
    let (view, cx) = app.add_window_view(|w, cx| {
        Area(cx.new(|cx| {
            TextareaState::new(w, cx)
                .rows(3)
                .default_value("ABCDE\n1\nABCDE\n".repeat(10))
        }))
    });
    cx.update(|w, _| w.activate_window());
    let field = cx.update(|w, cx| {
        let field = view.read(cx).0.clone();
        field.update(cx, |s, cx| {
            s.focus(w, cx);
            s.set_selected_text_range(3..3, w, cx);
        });
        field
    });
    cx.run_until_parked();
    let selection = |cx: &mut VisualTestContext| cx.update(|_, cx| field.read(cx).buffer.current.selection);
    let first_y = |cx: &mut VisualTestContext| cx.update(|_, cx| field.read(cx).layout.as_ref().unwrap().position(0).y);
    cx.simulate_keystrokes("up");
    assert_eq!(selection(cx), Selection::at(0));
    cx.update(|w, cx| field.update(cx, |s, cx| s.set_selected_text_range(3..3, w, cx)));
    cx.run_until_parked();
    let top = first_y(cx);
    let position = point(px(20.), px(20.));
    cx.simulate_mouse_move(position, None, Modifiers::default());
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-120.))),
        touch_phase: TouchPhase::Started,
        ..Default::default()
    });
    cx.run_until_parked();
    assert!(first_y(cx) < top);
    assert_eq!(selection(cx), Selection::at(3));
    cx.simulate_keystrokes("up");
    assert_eq!(selection(cx), Selection::at(0));
    // The original column survives a short intermediate line.
    cx.simulate_keystrokes("down down");
    assert_eq!(selection(cx), Selection::at(11));
}

#[test]
fn hiding_an_ancestor_stops_the_caret_without_a_final_paint() {
    let mut app = TestAppContext::single();
    let (view, _, cx) = focused_field(&mut app);
    view.update(cx, |v, cx| {
        v.hidden = true;
        cx.notify();
    });
    assert_idle(&view, cx);
}

#[test]
fn selection_and_composition_pause_blinking_until_the_edit_is_committed() {
    let mut app = TestAppContext::single();
    let (view, field, cx) = focused_field(&mut app);
    cx.simulate_input("a");
    cx.update(|w, cx| field.update(cx, |s, cx| s.set_selected_text_range(0..1, w, cx)));
    assert_idle(&view, cx);
    cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            s.replace_and_mark_text_in_range(None, "ni", Some(2..2), w, cx)
        });
    });
    assert_idle(&view, cx);
    assert!(cx.update(|_, cx| field.read(cx).caret));
    cx.update(|w, cx| field.update(cx, |s, cx| s.unmark_text(w, cx)));
    cx.run_until_parked();
    tick(cx);
    assert!(!cx.update(|_, cx| field.read(cx).caret));
}

#[test]
fn typing_groups_end_at_750ms_since_the_previous_grapheme() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let field = cx.update(|w, cx| cx.new(|cx| InputState::new(w, cx)));
    for (delay, text) in [(0, "a"), (749, "b"), (749, "c"), (750, "d")] {
        cx.executor().advance_clock(Duration::from_millis(delay));
        cx.update(|w, cx| field.update(cx, |s, cx| s.replace_text_in_range(None, text, w, cx)));
    }
    cx.update(|_, cx| {
        field.update(cx, |s, _| {
            assert_eq!(s.value(), "abcd");
            assert!(s.buffer.undo(false));
            assert_eq!(s.value(), "abc");
            assert!(s.buffer.undo(false));
            assert_eq!(s.value(), "");
            assert!(!s.buffer.undo(false));
        });
    });
}

#[test]
fn conversion_replaces_the_selected_utf16_span_once_and_undo_restores_it() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let events = Rc::new(RefCell::new(Vec::new()));
    let field = cx.update(|w, cx| {
        let field = cx.new(|cx| InputState::new(w, cx).default_value("a🙂xy!"));
        let log = events.clone();
        cx.subscribe(&field, move |_, event: &InputEvent, _| {
            log.borrow_mut().push(event.clone())
        })
        .detach();
        field
    });
    cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            s.set_selected_text_range(3..5, w, cx);
            s.replace_and_mark_text_in_range(None, "ni", Some(1..2), w, cx);
            assert_eq!(s.marked_text_range(w, cx), Some(3..5));
            assert_eq!(s.selected_text_range(false, w, cx).unwrap().range, 4..5);
            s.replace_and_mark_text_in_range(None, "nihao", Some(5..5), w, cx);
            assert_eq!(s.marked_text_range(w, cx), Some(3..8));
            assert_eq!(s.value(), "a🙂xy!");
            assert_eq!(s.text_for_range(3..8, &mut None, w, cx).as_deref(), Some("nihao"));
        });
    });
    assert!(events.borrow().is_empty());
    cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            s.replace_text_in_range(None, "\u{4f60}\u{597d}", w, cx);
            s.unmark_text(w, cx);
            assert_eq!(s.value(), "a🙂\u{4f60}\u{597d}!");
            assert_eq!(s.selected_text_range(false, w, cx).unwrap().range, 5..5);
            assert!(s.buffer.undo(false));
            assert_eq!(s.value(), "a🙂xy!");
            assert_eq!(s.selected_text_range(false, w, cx).unwrap().range, 3..5);
            assert!(s.buffer.undo(true));
            assert!(!s.buffer.undo(true));
            s.set_value("external", w, cx);
            assert!(!s.buffer.undo(false));
        });
    });
    assert_eq!(*events.borrow(), [InputEvent::Change]);
}

#[test]
fn marked_selection_tracks_utf16_offsets_across_normalized_newlines() {
    fn check<const MULTI: bool>(expected: &str) {
        let mut app = TestAppContext::single();
        let cx = app.add_empty_window();
        cx.update(|w, cx| {
            let field = cx.new(|cx| super::TextState::<MULTI>::new(w, cx).default_value("前后"));
            field.update(cx, |s, cx| {
                s.set_selected_text_range(1..1, w, cx);
                s.replace_and_mark_text_in_range(None, "a\r\n🙂\r\nb", Some(3..5), w, cx);
                assert_eq!(s.selected_text_range(false, w, cx).unwrap().range, 3..5);
                assert_eq!(s.text_for_range(3..5, &mut None, w, cx).as_deref(), Some("🙂"));
                assert_eq!(s.value(), "前后");
                s.unmark_text(w, cx);
                assert_eq!(s.value(), expected);
                assert!(s.buffer.undo(false));
                assert_eq!(s.value(), "前后");
                assert!(!s.buffer.undo(false));
            });
        });
    }

    check::<false>("前a 🙂 b后");
    check::<true>("前a\n🙂\nb后");
}

#[test]
fn cancelled_rejected_and_unchanged_marked_edits_do_not_notify_the_owner() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let changes = Rc::new(RefCell::new(Vec::new()));
    let field = cx.update(|w, cx| {
        let field = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value("12")
                .validate(|s, _| s.bytes().all(|b| b.is_ascii_digit()))
        });
        let log = changes.clone();
        cx.subscribe(&field, move |field, event: &InputEvent, cx| {
            if *event == InputEvent::Change {
                log.borrow_mut().push(field.read(cx).value());
            }
        })
        .detach();
        field
    });
    cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            s.replace_and_mark_text_in_range(Some(0..1), "p", None, w, cx);
            s.replace_and_mark_text_in_range(None, "", None, w, cx);
            assert_eq!(s.value(), "12");
            assert!(!s.is_composing());
            s.replace_and_mark_text_in_range(Some(1..2), "alpha", None, w, cx);
            s.unmark_text(w, cx);
            s.replace_and_mark_text_in_range(Some(1..2), "beta", None, w, cx);
            s.replace_text_in_range(None, "x", w, cx);
            s.replace_and_mark_text_in_range(Some(1..2), "2", None, w, cx);
            s.unmark_text(w, cx);
            assert_eq!(s.value(), "12");
            assert!(!s.buffer.undo(false));
        });
    });
    assert!(changes.borrow().is_empty());
    cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            s.replace_and_mark_text_in_range(Some(1..2), "3", None, w, cx);
            s.unmark_text(w, cx);
            s.unmark_text(w, cx);
        });
    });
    assert_eq!(changes.borrow().as_slice(), ["13"]);
}

#[test]
fn native_ranges_clip_at_scalar_boundaries_and_passwords_never_export_plaintext() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    cx.update(|w, cx| {
        let field = cx.new(|cx| InputState::new(w, cx).default_value("a🙂b").masked(true));
        field.update(cx, |s, cx| {
            assert_eq!(s.text_length_utf16(w, cx), Some(4));
            s.set_selected_text_range(0..usize::MAX, w, cx);
            for _ in 0..2 {
                assert!(!s.can_copy());
                let mut adjusted = None;
                assert_eq!(s.text_for_range(0..usize::MAX, &mut adjusted, w, cx).unwrap(), "••••");
                assert_eq!(adjusted, Some(0..4));
                assert!(!s.text_input_configuration(w, cx).suggestions);
                s.toggle_masked(w, cx);
            }
            s.replace_text_in_range(Some(2..usize::MAX), "!", w, cx);
            assert_eq!(s.value(), "a🙂!");
            s.replace_text_in_range(Some(1..3), "z", w, cx);
            assert_eq!(s.value(), "az!");
        });
    });
}

#[test]
fn paste_normalizes_platform_newlines_and_multiline_keeps_trailing_rows() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    cx.update(|w, cx| {
        let field = cx.new(|cx| InputState::new(w, cx));
        let area = cx.new(|cx| TextareaState::new(w, cx));
        let pasted = "a\r\nb\rc\n";
        field.update(cx, |s, cx| s.replace_text_in_range(None, pasted, w, cx));
        area.update(cx, |s, cx| s.replace_text_in_range(None, pasted, w, cx));
        assert_eq!(field.read(cx).value(), "a b c ");
        assert_eq!(area.read(cx).value(), "a\nb\nc\n");
    });
}

#[test]
fn double_click_finds_a_chinese_word_without_joining_adjacent_scripts() {
    let words = [
        "你好",
        "世界",
        "，",
        "Treen42",
        "复制",
        "文本",
        "。",
        "\n",
        "可以",
        "複製",
        "👩‍💻",
        "复制\u{fe00}",
        "！",
        "e\u{301}",
    ];
    let doc = Snapshot {
        text: words.concat().into(),
        ..Default::default()
    };
    let mut start = 0;
    for word in words {
        for (offset, _) in word.char_indices() {
            let clicked = start + offset;
            assert_eq!(&doc.text[doc.word_at(clicked).range()], word, "at byte {clicked}");
        }
        start += word.len();
    }
    assert_eq!(doc.word_at(doc.text.len()), Selection::at(doc.text.len()));
}

#[test]
fn double_click_in_a_long_run_keeps_utf8_boundaries() {
    let padding = "𠮷".repeat(300);
    let doc = Snapshot {
        text: format!("{padding}复制{padding}").into(),
        ..Default::default()
    };
    for offset in [0, "复".len()] {
        let range = doc.word_at(padding.len() + offset).range();
        assert_eq!(&doc.text[range], "复制");
    }
}

#[test]
fn double_click_in_a_field_targets_the_glyph_even_on_its_right_half() {
    let mut app = TestAppContext::single();
    let (_, field, cx) = focused_field(&mut app);
    cx.update(|w, cx| field.update(cx, |s, cx| s.set_value("复制文本", w, cx)));
    cx.run_until_parked();
    let position = cx.update(|_, cx| {
        let layout = field.read(cx).layout.as_ref().unwrap();
        layout.position("复制".len()) + point(px(-1.), px(2.))
    });
    cx.simulate_event(gpui::MouseDownEvent {
        button: gpui::MouseButton::Left,
        position,
        click_count: 2,
        ..Default::default()
    });
    cx.update(|_, cx| {
        let doc = &field.read(cx).buffer.current;
        assert_eq!(&doc.text[doc.selection.range()], "复制");
    });
}

#[test]
fn motion_uses_graphemes_and_a_new_edit_after_undo_discards_redo() {
    let mut buffer = Buffer::default();
    let now = std::time::Instant::now();
    for text in ["a", "e\u{301}", "👩‍💻"] {
        assert!(buffer.edit(buffer.target(), text, now, |_| true));
    }
    let last = buffer.current.previous(false);
    assert_eq!(&buffer.current.text[last..], "👩‍💻");
    buffer.select(Selection::at(last));
    assert_eq!(buffer.current.previous(false), 1);
    assert_eq!(buffer.current.next(false), buffer.current.text.len());
    assert!(buffer.undo(false));
    assert!(buffer.committed().is_empty());
    assert!(buffer.edit(buffer.target(), "other", now, |_| true));
    assert!(!buffer.undo(true));
}

#[test]
fn stepping_keeps_decimal_precision_and_respects_fractional_bounds() {
    let number = Number {
        step: 0.1,
        min: Some(0.),
        max: Some(0.35),
    };
    assert_eq!(number.next("0.2", Spin::Increase).as_deref(), Some("0.3"));
    assert_eq!(number.next("0.20", Spin::Increase).as_deref(), Some("0.30"));
    assert_eq!(number.next("0.3", Spin::Increase).as_deref(), Some("0.35"));
    assert_eq!(number.next("0.35", Spin::Increase), None);
    assert_eq!(number.next("", Spin::Decrease), None);
    assert_eq!(number.on_blur("4").as_deref(), Some("0.35"));
    assert_eq!(number.on_blur("-2").as_deref(), Some("0"));
    for draft in ["", "-", ".", "-."] {
        assert!(Number::accepts(draft));
        assert_eq!(number.on_blur(draft), None);
    }
    for invalid in ["0.0.1", "inf", "NaN", "--2", "1 2"] {
        assert!(!Number::accepts(invalid));
    }
}

#[test]
fn numeric_updates_preserve_live_limits_and_only_user_edits_emit_changes() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let events = Rc::new(RefCell::new(Vec::new()));
    let field = cx.update(|w, cx| {
        let field = cx.new(|cx| InputState::new(w, cx).min(1.).max(10.).default_value("10"));
        let log = events.clone();
        cx.subscribe(&field, move |_, event: &InputEvent, _| {
            log.borrow_mut().push(event.clone())
        })
        .detach();
        field
    });
    cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            s.numeric = true;
            s.set_step(0.25, w, cx);
            for (min, max) in [(11., 0.), (f64::NAN, f64::NAN), (f64::NEG_INFINITY, f64::INFINITY)] {
                s.set_max(Some(max), w, cx);
                s.set_min(Some(min), w, cx);
                s.set_step(max, w, cx);
                assert_eq!(
                    s.number,
                    Number {
                        min: Some(1.),
                        max: Some(10.),
                        step: 0.25
                    }
                );
                assert!(!s.can_spin(Spin::Increase));
            }
            s.set_max(None, w, cx);
            assert!(s.can_spin(Spin::Increase));
            s.set_min(Some(10.), w, cx);
            assert!(!s.can_spin(Spin::Decrease));
            s.set_min(None, w, cx);
            assert!(s.can_spin(Spin::Decrease));
            for text in ["", "-", ".", "-.", "inf", "NaN"] {
                s.set_value(text, w, cx);
                assert_eq!(s.numeric_value(), None);
            }
            s.set_value("10.00", w, cx);
            s.set_max(Some(5.), w, cx);
            assert_eq!(s.value(), "10.00");
            assert_eq!(s.numeric_value(), Some(10.));
        });
    });
    assert!(events.borrow().is_empty());
    cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            s.on_blur(w, cx);
            assert_eq!(s.numeric_value(), Some(5.));
            s.spin(Spin::Decrease, w, cx);
            assert_eq!(s.value(), "4.75");
        });
    });
    assert_eq!(
        *events.borrow(),
        [InputEvent::Change, InputEvent::Blur, InputEvent::Change]
    );
}

#[test]
fn stepping_places_the_caret_after_the_value_and_undo_restores_the_selection() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    cx.update(|w, cx| {
        let field = cx.new(|cx| InputState::new(w, cx).default_value("9.90").step(0.1).max(10.));
        field.update(cx, |s, cx| {
            s.numeric = true;
            s.set_selected_text_range(2..4, w, cx);
            s.spin(Spin::Increase, w, cx);
            assert_eq!(s.value(), "10.00");
            assert_eq!(s.selected_text_range(false, w, cx).unwrap().range, 5..5);
            assert!(!s.can_spin(Spin::Increase));
            s.spin(Spin::Increase, w, cx);
            assert!(s.buffer.undo(false));
            assert_eq!(s.value(), "9.90");
            assert_eq!(s.selected_text_range(false, w, cx).unwrap().range, 2..4);
            assert!(!s.buffer.undo(false));
        });
    });
}

#[test]
fn conversion_clamped_on_blur_is_one_edit_before_the_blur_event() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let events = Rc::new(RefCell::new(Vec::new()));
    let field = cx.update(|w, cx| {
        let field = cx.new(|cx| InputState::new(w, cx).default_value("5").max(10.));
        let log = events.clone();
        cx.subscribe(&field, move |_, event: &InputEvent, _| {
            log.borrow_mut().push(event.clone())
        })
        .detach();
        field
    });
    cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            s.numeric = true;
            s.replace_and_mark_text_in_range(Some(0..1), "99", None, w, cx);
            s.on_blur(w, cx);
            assert_eq!(s.value(), "10");
            assert!(s.buffer.undo(false));
            assert_eq!(s.value(), "5");
        });
    });
    assert_eq!(*events.borrow(), [InputEvent::Change, InputEvent::Blur]);
}

#[test]
fn local_edits_in_large_documents_keep_grouping_and_restore_reversed_selections() {
    let now = std::time::Instant::now();
    let mut buffer = Buffer::default();
    let prefix = "a".repeat(2 * 1024 * 1024);
    let text = format!("{prefix}🙂\nlast");
    let start = prefix.len();
    let selection = Selection {
        anchor: start + "🙂".len(),
        head: start,
    };
    buffer.reset(text.clone().into(), true);
    buffer.select(selection);
    assert!(buffer.edit(buffer.target(), "新", now, |_| true));
    for ch in ["文", "e\u{301}", "🎨"] {
        assert!(buffer.edit(buffer.target(), ch, now, |_| true));
    }
    let final_text = buffer.current.text.clone();
    let final_selection = buffer.current.selection;
    assert_eq!(&final_text[start..], "新文e\u{301}🎨\nlast");
    assert!(buffer.undo(false));
    assert_eq!(&buffer.current.text[start..], "新\nlast");
    assert!(buffer.undo(false));
    assert_eq!(buffer.current.text.as_str(), text);
    assert_eq!(buffer.current.selection, selection);
    assert!(!buffer.undo(false));
    assert!(buffer.undo(true));
    assert!(buffer.undo(true));
    assert_eq!(buffer.current.text, final_text);
    assert_eq!(buffer.current.selection, final_selection);
    buffer.mark(start..final_selection.head, "shi", 3..3);
    buffer.mark(buffer.target(), "是", 3..3);
    assert!(buffer.unmark(|_| true));
    assert_eq!(&buffer.current.text[start..], "是\nlast");
    assert!(buffer.undo(false));
    assert_eq!(buffer.current.text, final_text);
}

#[test]
fn composition_can_change_its_target_before_committing() {
    let mut buffer = Buffer::default();
    buffer.reset("start text".into(), false);
    buffer.mark(6..10, "first", 5..5);
    buffer.mark(0..5, "next", 4..4);
    assert!(buffer.unmark(|_| true));
    assert_eq!(buffer.committed(), "next first");
    assert!(buffer.undo(false));
    assert_eq!(buffer.committed(), "start text");
    assert!(buffer.undo(true));
    assert_eq!(buffer.committed(), "next first");
}
