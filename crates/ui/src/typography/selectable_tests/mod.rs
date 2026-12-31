//! Read-only text fixtures and single-block selection tests.

mod blocks;
mod inline;
mod scopes;
mod scroll;

use crate::{
    ActiveTheme as _, Typography, selectable_text,
    tests::{accessibility_nodes, press, themed_app},
};
use gpui::{
    Background, ClipboardItem, Context, InteractiveElement, IntoElement, Modifiers, MouseButton, MouseDownEvent,
    ParentElement, Render, Styled, VisualTestContext, Window, div, point, px,
};

// GPUI's test font advances 6 px per glyph at this size.
const TEST_FONT_SIZE: gpui::Pixels = px(10.);

struct Paragraph(&'static str);

impl Render for Paragraph {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // "alpha beta" wraps before "beta".
        div().pt(px(16.)).child(
            Typography::body(self.0)
                .selectable(true)
                .w(px(48.))
                .text_size(TEST_FONT_SIZE)
                .line_height(px(16.)),
        )
    }
}

fn assert_copy(cx: &mut VisualTestContext, expected: &str) {
    cx.write_to_clipboard(ClipboardItem::new_string("untouched".into()));
    let copy = cx.update(|_, cx| if cx.platform_info().is_mac() { "cmd-c" } else { "ctrl-c" });
    press(cx, copy);
    assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some(expected));
}

fn click_text(cx: &mut VisualTestContext, x: f32, y: f32, click_count: usize) {
    let position = point(px(x), px(y));
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position,
        click_count,
        ..Default::default()
    });
    cx.simulate_mouse_up(position, MouseButton::Left, Modifiers::default());
}

#[test]
fn a_clipboard_command_can_follow_focus_before_the_next_paint() {
    use treen_base::input::ClipboardAction;

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Paragraph("alpha"));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        let target = w.focused(cx).unwrap();
        target.dispatch_action(&ClipboardAction::SelectAll, w, cx);
    });
    assert_copy(cx, "alpha");
}

#[test]
fn inline_tab_stops_keep_distinct_clipboard_targets_and_release_removed_labels() {
    use treen_base::input::ClipboardAction;

    struct Page(bool);
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(Typography::body("first").selectable(true))
                .child(Typography::code("cargo test").selectable(true))
                .children(self.0.then(|| Typography::small("last").selectable(true)))
        }
    }

    let mut app = themed_app();
    let (page, cx) = app.add_window_view(|_, _| Page(true));
    let mut advance = |expected| {
        let handle = cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.focus_next(cx);
            let handle = w.focused(cx).unwrap();
            handle.dispatch_action(&ClipboardAction::SelectAll, w, cx);
            handle.downgrade()
        });
        assert_copy(cx, expected);
        handle
    };
    let first = advance("first");
    advance("cargo test");
    let last = advance("last");
    advance("first");
    page.update(cx, |page, cx| {
        page.0 = false;
        cx.notify();
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.update(|w, _| {
        assert!(last.upgrade().is_none());
        assert!(first.upgrade().unwrap().is_focused(w));
    });
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        for text in ["first", "cargo test"] {
            assert_eq!(nodes.values().filter(|n| n["aria"]["value"] == text).count(), 1);
        }
        assert!(first.upgrade().unwrap().is_focused(w));
    });
    assert_copy(cx, "first");
}

#[test]
fn selectable_body_uses_the_same_wrapped_rows_as_plain_text() {
    struct Page;
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().children([17.75, 43.25, 67., 180.75].map(|width| {
                div()
                    .w(px(width))
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(Typography::body("中英文 test 测试"))
                    .child(Typography::body(gpui::text!(id = width as usize, "中英文 test 测试")).selectable(true))
                    .on_children_prepainted(|rows, _, _| {
                        assert_eq!(rows[0].size, rows[1].size);
                        assert_eq!(rows[0].left(), rows[1].left());
                    })
            }))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Page);
    for scale in [1.25, 1.5, 2., 3.] {
        cx.simulate_scale_factor_change(scale);
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }
}

#[test]
fn a_plain_selectable_label_accepts_a_menu_action_immediately_after_focus() {
    use crate::menu::{ShowContextMenu, context_menus};

    struct Page;
    impl Render for Page {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(Typography::body(gpui::text!(id = "label", "中文")).selectable(true))
                .children(context_menus(w, cx))
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Page);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        assert_eq!(nodes.values().filter(|n| n["aria"]["value"] == "中文").count(), 1);
        w.focus_next(cx);
        w.focused(cx).unwrap().dispatch_action(&ShowContextMenu, w, cx);
        w.draw(cx).clear(cx);
        assert!(accessibility_nodes(w).values().any(|n| n["aria"]["role"] == "MenuItem"));
    });
    press(cx, "enter");
    assert_copy(cx, "中文");
}

#[test]
fn a_drag_can_finish_and_an_outside_press_can_clear_it_before_repaint() {
    use gpui::{MouseUpEvent, PlatformInput};

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Paragraph("alpha"));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let press = |y| {
            PlatformInput::MouseDown(MouseDownEvent {
                position: point(px(1.), px(y)),
                button: MouseButton::Left,
                click_count: 1,
                ..Default::default()
            })
        };
        w.dispatch_event(press(24.), cx);
        w.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                position: point(px(18.), px(24.)),
                button: MouseButton::Left,
                ..Default::default()
            }),
            cx,
        );
        let focus = w.focused(cx).unwrap();
        let copy = treen_base::input::ClipboardAction::Copy;
        focus.dispatch_action(&copy, w, cx);
        assert_eq!(
            cx.read_from_clipboard().and_then(|item| item.text()).as_deref(),
            Some("alp")
        );
        w.dispatch_event(press(100.), cx);
    });
    assert_copy(cx, "untouched");
}

#[test]
fn dragging_beyond_either_edge_preserves_hard_breaks_and_ends_on_release() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Paragraph("alpha beta\n尾行🙂"));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let left = MouseButton::Left;
    let modifiers = Modifiers::default();
    for (start, outside, expected) in [(24., 80., "pha beta\n尾行🙂"), (40., 8., "alpha be")] {
        let from = point(px(13.), px(start));
        let to = point(px(13.), px(outside));
        cx.simulate_mouse_down(from, left, modifiers);
        cx.simulate_mouse_move(to, left, modifiers);
        cx.simulate_mouse_up(to, left, modifiers);
        // A subsequent drag from elsewhere must not move the released endpoint.
        cx.simulate_mouse_move(from, left, modifiers);
        assert_copy(cx, expected);
    }
}

#[test]
fn repeated_clicks_select_a_word_then_the_whole_logical_line() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Paragraph("alpha beta\n尾行🙂"));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    for (click_count, expected, rows) in [(2, "beta", 1), (3, "alpha beta", 2)] {
        click_text(cx, 13., 40., click_count);
        assert_copy(cx, expected);
        cx.update(|w, cx| {
            let selection: Background = cx.theme().text_selection.into();
            assert_eq!(
                w.painted_quads().iter().filter(|q| q.background == selection).count(),
                rows
            );
        });
    }
}

#[test]
fn double_click_copies_the_same_chinese_word_from_either_character() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Paragraph("右键可以复制或全选。"));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    for x in [25., 35.] {
        click_text(cx, x, 24., 2);
        assert_copy(cx, "复制");
    }
}

#[test]
fn keyboard_focus_outlines_empty_selections_without_shading_the_paragraph() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Paragraph("alpha\nbeta"));
    let all = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        if cx.platform_info().is_mac() { "cmd-a" } else { "ctrl-a" }
    });
    for (key, selected) in [(all, true), ("escape", false)] {
        press(cx, key);
        cx.update(|w, cx| {
            let theme = cx.theme();
            let quads = w.painted_quads();
            let outline = quads.iter().find(|q| q.border_color == theme.ring.opacity(0.5));
            let highlights = quads
                .iter()
                .filter(|q| q.background.as_solid() == Some(theme.text_selection));
            if selected {
                assert_eq!(highlights.count(), 2);
                assert!(outline.is_none());
            } else {
                assert_eq!(highlights.count(), 0);
                assert!(outline.expect("keyboard focus outline").background.is_transparent());
            }
        });
    }
}

#[test]
fn keyboard_selection_uses_graphemes_and_clears_on_escape_or_replacement() {
    const TEXT: &str = "e\u{301}👩‍💻\n中文";
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Paragraph(TEXT));
    cx.simulate_accessibility_activation();
    let all = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        let mut labels = nodes.values().map(|n| &n["aria"]).filter(|a| a["role"] == "Label");
        assert_eq!(labels.next().unwrap()["value"], TEXT);
        assert!(labels.next().is_none());
        w.focus_next(cx);
        if cx.platform_info().is_mac() { "cmd-a" } else { "ctrl-a" }
    });
    press(cx, "shift-right");
    assert_copy(cx, "e\u{301}");
    press(cx, "shift-right");
    assert_copy(cx, "e\u{301}👩‍💻");
    press(cx, "shift-left");
    assert_copy(cx, "e\u{301}");
    press(cx, "escape");
    assert_copy(cx, "untouched");
    press(cx, all);
    assert_copy(cx, TEXT);
    view.update(cx, |paragraph, cx| {
        paragraph.0 = "a\u{301}👨‍💻\n中文";
        cx.notify();
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert_copy(cx, "untouched");
}

#[test]
fn a_reused_selection_keeps_its_focus_but_only_typography_opens_a_menu() {
    use crate::menu::context_menus;

    struct Page(bool);
    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            // Render both variants in the same scope. IntoElement on Typography
            // would otherwise add GPUI's component type to the element ID.
            let text = if self.0 {
                let label = Typography::body(gpui::text!(id = "shared", "alpha beta")).selectable(true);
                gpui::RenderOnce::render(label, window, cx).into_any_element()
            } else {
                treen_base::input::selectable_text(
                    "shared".into(),
                    "alpha beta".into(),
                    cx.theme().text_selection,
                    window,
                    cx,
                )
                .0
                .into_any_element()
            };
            div().child(text).children(context_menus(window, cx))
        }
    }

    let mut app = themed_app();
    let (page, cx) = app.add_window_view(|_, _| Page(true));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    click_text(cx, 10., 8., 2);
    let focus = cx.update(|w, cx| w.focused(cx).unwrap());
    for with_menu in [false, true] {
        page.update(cx, |page, cx| {
            page.0 = with_menu;
            cx.notify();
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(focus.is_focused(w));
        });
        assert_copy(cx, "alpha");
        let at = point(px(10.), px(8.));
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let has_items = accessibility_nodes(w).values().any(|n| n["aria"]["role"] == "MenuItem");
            assert_eq!(has_items, with_menu);
        });
    }
}

#[test]
fn clipboard_menu_targets_the_right_clicked_block_and_restores_focus() {
    use crate::menu::context_menus;
    struct Page;
    impl Render for Page {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .line_height(px(20.))
                .child(selectable_text("first", "First"))
                .child(selectable_text("second", "Second"))
                .children(context_menus(w, cx))
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Page);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    let at = point(px(10.), px(30.));
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        let items = nodes.values().map(|n| &n["aria"]).filter(|a| a["role"] == "MenuItem");
        assert_eq!(items.count(), 2);
    });
    // Copy is disabled with an empty selection. Down must land on Select All.
    press(cx, "down");
    press(cx, "enter");
    assert_copy(cx, "Second");

    cx.write_to_clipboard(ClipboardItem::new_string("untouched".into()));
    press(cx, "shift-f10");
    cx.update(|w, cx| {
        let selection: Background = cx.theme().text_selection.into();
        assert!(w.painted_quads().iter().any(|q| q.background == selection));
    });
    press(cx, "enter");
    assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("Second"));

    cx.simulate_mouse_down(point(px(10.), px(80.)), MouseButton::Left, Modifiers::default());
    assert_copy(cx, "untouched");
}

#[test]
fn pointer_and_highlight_follow_the_alignment_of_each_line() {
    use gpui::TextAlign;

    struct Sample(TextAlign);
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(120.))
                .text_size(TEST_FONT_SIZE)
                .line_height(px(16.))
                .text_align(self.0)
                .child(selectable_text("aligned", "0123456789\nword"))
        }
    }

    for (align, left) in [(TextAlign::Left, 0.), (TextAlign::Center, 48.), (TextAlign::Right, 96.)] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Sample(align));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let from = point(px(left + 6.), px(24.));
        let to = point(px(left + 24.), px(24.));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        assert_copy(cx, "ord");
        cx.update(|w, cx| {
            let selection: Background = cx.theme().text_selection.into();
            let quads = w.painted_quads();
            let highlight = quads.iter().find(|q| q.background == selection).unwrap();
            assert_eq!(highlight.bounds.left().as_f32(), (left + 6.) * w.scale_factor());
            assert_eq!(highlight.bounds.right().as_f32(), (left + 24.) * w.scale_factor());
        });
    }
}

#[test]
fn dragging_across_a_single_multibyte_glyph_uses_both_caret_positions() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Paragraph("你"));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_mouse_down(point(px(1.), px(24.)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(point(px(5.), px(24.)), MouseButton::Left, Modifiers::default());
    assert_copy(cx, "你");
}

#[test]
fn an_ellipsis_never_maps_a_visible_suffix_to_an_unrelated_prefix() {
    const PATH: &str = "documents/reports/summary.txt";
    struct Path;
    impl Render for Path {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(64.))
                .whitespace_nowrap()
                .text_ellipsis_start()
                .child(selectable_text("path", PATH))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Path);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_mouse_down(point(px(18.), px(8.)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(point(px(56.), px(8.)), MouseButton::Left, Modifiers::default());
    assert_copy(cx, "untouched");
    cx.dispatch_action(treen_base::input::ClipboardAction::SelectAll);
    assert_copy(cx, PATH);
}

#[test]
fn dragging_after_double_click_keeps_whole_chinese_words_and_wrapped_logical_lines() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Paragraph("右键可以复制或全选。\nalpha beta"));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let left = MouseButton::Left;
    let modifiers = Modifiers::default();
    for (count, x, y, expected) in [
        (2, 13., 24., "可以复制"),
        (3, 14., 56., "右键可以复制或全选。\nalpha beta"),
    ] {
        cx.simulate_event(MouseDownEvent {
            button: left,
            position: point(px(31.), px(24.)),
            click_count: count,
            ..Default::default()
        });
        cx.simulate_mouse_up(point(px(x), px(y)), left, modifiers);
        assert_copy(cx, expected);
    }
}

#[test]
fn shift_click_follows_keyboard_selection_and_resets_after_replacing_the_anchor() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Paragraph("alpha"));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    click_text(cx, 12., 24., 1);
    press(cx, "shift-right");
    assert_copy(cx, "p");
    let extend = |cx: &mut VisualTestContext| {
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        let end = point(px(30.), px(24.));
        cx.simulate_mouse_down(end, MouseButton::Left, shift);
        cx.simulate_mouse_up(end, MouseButton::Left, shift);
    };
    extend(cx);
    assert_copy(cx, "pha");
    view.update(cx, |page, cx| {
        page.0 = "omega";
        cx.notify();
    });
    extend(cx);
    assert_copy(cx, "untouched");
}
