use super::*;

#[test]
fn highlighted_code_copies_plain_text_across_runs_and_lines() {
    const CODE: &str = "let a = \"中文\";\n    other();";
    struct Code;
    impl Render for Code {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mark = gpui::HighlightStyle {
                underline: Some(gpui::UnderlineStyle {
                    thickness: px(1.),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let quoted = CODE.find('"').unwrap()..CODE.rfind('"').unwrap() + 1;
            Typography::code(CODE)
                .selectable(true)
                .with_highlights([(0..3, mark), (quoted, mark)])
                .text_size(TEST_FONT_SIZE)
                .line_height(px(16.))
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Code);
    let left = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        cx.theme().space().s4
    });
    cx.simulate_mouse_down(point(left + px(24.), px(8.)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(point(left + px(54.), px(24.)), MouseButton::Left, Modifiers::default());
    assert_copy(cx, "a = \"中文\";\n    other");
    cx.update(|w, _| assert_eq!(w.painted_underlines().len(), 2));
}

#[test]
fn inline_code_background_fits_the_text_in_both_themes_with_or_without_selection() {
    use treen_theme::{ThemeAppearance, ThemeConfig};

    struct Sample;
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(280.)).children([false, true].map(|enabled| {
                Typography::code("cargo")
                    .selectable(enabled)
                    .text_size(TEST_FONT_SIZE)
                    .line_height(px(20.))
            }))
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Sample);
    for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        cx.update(|w, cx| {
            ThemeConfig::for_mode(mode).resolve().unwrap().install(cx);
            w.refresh();
            w.draw(cx).clear(cx);
            let theme = cx.theme();
            let scale = w.scale_factor();
            let width = (px(30.) + theme.space().s4 * 2.).as_f32() * scale;
            let quads = w.painted_quads();
            for top in [0., 20.] {
                assert!(quads.iter().any(|q| {
                    q.background.as_solid() == Some(theme.muted)
                        && q.corner_radii.top_left.as_f32() == theme.radius().r6.as_f32() * scale
                        && q.bounds.top().as_f32() == top * scale
                        && q.bounds.size.width.as_f32() == width
                }));
            }
        });
        click_text(cx, 12., 28., 2);
        assert_copy(cx, "cargo");
        cx.update(|w, cx| {
            let quads = w.painted_quads();
            let highlight = quads
                .iter()
                .find(|q| q.background.as_solid() == Some(cx.theme().text_selection))
                .unwrap();
            assert_eq!(
                highlight.bounds.left().as_f32(),
                cx.theme().space().s4.as_f32() * w.scale_factor()
            );
            assert_eq!(highlight.bounds.size.width.as_f32(), 30. * w.scale_factor());
        });
        press(cx, "escape");
    }
}

#[test]
fn code_selection_is_opt_in_and_does_not_capture_the_adjacent_copy_button() {
    const CODE: &str = "cargo test";
    struct Code(bool);
    impl Render for Code {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Typography::code(CODE.to_owned())
                .selectable(self.0)
                .flex()
                .text_size(TEST_FONT_SIZE)
                .line_height(px(20.))
                .child(crate::Button::copy("copy", CODE))
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Code(false));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    click_text(cx, 10., 8., 2);
    assert_copy(cx, "untouched");
    view.update(cx, |view, cx| {
        view.0 = true;
        cx.notify();
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    click_text(cx, 10., 8., 2);
    assert_copy(cx, "cargo");
    cx.simulate_click(point(px(70.), px(8.)), Modifiers::default());
    assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some(CODE));
}

#[test]
fn selection_survives_adding_a_copy_button_and_enabling_accessibility() {
    const CODE: &str = "cargo test";
    struct Sample(bool);
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let code = Typography::code(gpui::text!(id = "cmd", CODE)).selectable(true);
            if self.0 {
                code.child(crate::Button::copy("copy", CODE))
            } else {
                code
            }
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Sample(false));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    click_text(cx, 12., 8., 2);
    assert_copy(cx, "cargo");
    let focus = cx.update(|w, cx| w.focused(cx).unwrap());
    cx.simulate_accessibility_activation();
    for show in [true, false] {
        view.update(cx, |v, cx| {
            v.0 = show;
            cx.notify();
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(focus.is_focused(w));
            let nodes = accessibility_nodes(w);
            assert_eq!(nodes.values().filter(|n| n["aria"]["value"] == CODE).count(), 1);
        });
        assert_copy(cx, "cargo");
    }
}

fn code_bounds(w: &Window, cx: &gpui::App) -> Vec<gpui::Bounds<gpui::ScaledPixels>> {
    let mut bounds = w
        .painted_quads()
        .into_iter()
        .filter(|q| q.background.as_solid() == Some(cx.theme().muted))
        .map(|q| q.bounds)
        .collect::<Vec<_>>();
    // GPUI may split a rounded rectangle into multiple primitives.
    bounds.dedup();
    bounds
}

#[test]
fn standalone_code_wraps_in_narrow_columns_with_or_without_selection() {
    const CODE: &str = "cargo test --workspace";
    struct Columns;
    impl Render for Columns {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(88.))
                .flex()
                .flex_col()
                .items_center()
                .child(Typography::code(gpui::text!(id = "static", CODE)))
                .child(Typography::code(gpui::text!(id = "selectable", CODE)).selectable(true))
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Columns);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let scale = w.scale_factor();
        let chips = code_bounds(w, cx);
        assert_eq!(chips.len(), 2);
        assert_eq!(chips[0].size, chips[1].size);
        assert!(chips[0].left().as_f32() >= 0.);
        assert!(chips[0].right().as_f32() <= 88. * scale);
        assert!(chips[0].size.height.as_f32() > 30. * scale);
        let nodes = accessibility_nodes(w);
        assert_eq!(nodes.values().filter(|n| n["aria"]["value"] == CODE).count(), 2);
    });
}

#[test]
fn inline_code_keeps_the_same_bounds_when_selection_toggles_at_fractional_scale() {
    struct Column(bool);
    impl Render for Column {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .items_center()
                .w(px(67.))
                .child(Typography::code("cargo test").selectable(self.0))
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Column(false));
    for scale in [1.25, 1.5, 2.] {
        cx.simulate_scale_factor_change(scale);
        let mut bounds = |enabled| {
            view.update(cx, |view, cx| {
                view.0 = enabled;
                cx.notify();
            });
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                let chips = code_bounds(w, cx);
                assert_eq!(chips.len(), 1);
                chips[0]
            })
        };
        assert_eq!(bounds(false), bounds(true));
    }
}

#[test]
fn wrapped_inline_code_shares_a_drag_but_keeps_its_own_keyboard_target() {
    use treen_base::input::ClipboardAction;

    struct Page;
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(66.))
                .child(Typography::code("cargo test").selectable(true))
                .child(Typography::code("build").selectable(true))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Page);
    cx.simulate_accessibility_activation();
    let (first, second) = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let chips = code_bounds(w, cx);
        assert_eq!(chips.len(), 2);
        assert!(chips[0].size.height > chips[1].size.height);
        let last_row = |i: usize| (chips[i].bottom().as_f32() - chips[1].size.height.as_f32() / 2.) / w.scale_factor();
        (last_row(0), last_row(1))
    });
    cx.simulate_mouse_down(point(px(5.), px(first)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(point(px(46.), px(second)), MouseButton::Left, Modifiers::default());
    assert_copy(cx, "test\nbuild");
    cx.update(|w, cx| {
        let first = w.focused(cx).unwrap();
        w.focus_next(cx);
        assert!(!first.is_focused(w));
        w.focused(cx)
            .unwrap()
            .dispatch_action(&ClipboardAction::SelectAll, w, cx);
    });
    assert_copy(cx, "build");
}

#[test]
fn plain_code_keeps_its_measured_breaks_after_a_resize_or_text_change() {
    struct Column(f32, &'static str);
    impl Render for Column {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(200.)).child(
                div()
                    .w(gpui::relative(self.0 / 200.))
                    .underline()
                    .child(Typography::code(gpui::text!(id = "plain", self.1)))
                    .child(Typography::code(gpui::text!(id = "selectable", self.1)).selectable(true)),
            )
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Column(200., "cargo"));
    cx.simulate_scale_factor_change(2.);
    for (width, text) in [
        (52., "abc def ghi xyz"),
        (52., "abcdefghijklmno"),
        // At 14 px the nine glyphs and padding take 83.6 px. The two
        // widths snap to the same box but straddle a line break.
        (83.65, "123456789"),
        (83.45, "123456789"),
        (200., "cargo"),
    ] {
        view.update(cx, |column, cx| {
            *column = Column(width, text);
            cx.notify();
        });
        for _ in 0..2 {
            cx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
                let chips = code_bounds(w, cx);
                assert_eq!(chips.len(), 2);
                assert_eq!(chips[0].bottom(), chips[1].top(), "{width} {text}");
                assert_eq!(chips[0].size.height, chips[1].size.height, "{width} {text}");
                assert!(!w.painted_underlines().is_empty());
            });
        }
    }
}

#[test]
fn wrapped_code_updates_decorations_without_changing_its_text_or_width() {
    struct Column(Option<gpui::Hsla>);
    impl Render for Column {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut row = div().w(px(88.));
            if let Some(color) = self.0 {
                row = row.text_color(color).underline();
            }
            const CODE: &str = "cargo test --workspace";
            row.child(Typography::code(CODE))
                .child(Typography::code(CODE).selectable(true))
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Column(None));
    for color in [Some(gpui::red()), Some(gpui::blue()), None] {
        view.update(cx, |column, cx| {
            column.0 = color;
            cx.notify();
        });
        for _ in 0..2 {
            cx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
                let chips = code_bounds(w, cx);
                assert_eq!(chips.len(), 2);
                assert_eq!(chips[0].size, chips[1].size);
                let lines = w.painted_underlines();
                if let Some(color) = color {
                    assert!(lines.iter().all(|line| line.color == color));
                    for chip in chips {
                        assert!(lines.iter().any(|line| chip.contains(&line.bounds.origin)));
                    }
                } else {
                    assert!(lines.is_empty());
                }
            });
        }
    }
}

#[test]
fn a_tall_sibling_does_not_stretch_the_code_or_its_selection_target() {
    struct Row;
    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .child(Typography::code("cargo"))
                .child(Typography::code("cargo").selectable(true))
                .child(div().size(px(60.)))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Row);
    let left = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let chips = code_bounds(w, cx);
        assert_eq!(chips.len(), 2);
        assert_eq!(chips[0].size, chips[1].size);
        assert!(chips[1].size.height.as_f32() < 60. * w.scale_factor());
        chips[1].left().as_f32() / w.scale_factor()
    });
    click_text(cx, left + 8., 8., 2);
    assert_copy(cx, "cargo");
    click_text(cx, left + 8., 46., 2);
    assert_copy(cx, "untouched");
    cx.simulate_mouse_down(point(px(left + 8.), px(46.)), MouseButton::Right, Modifiers::default());
    cx.update(|w, cx| assert!(crate::menu::context_menus(w, cx).is_none()));
}

#[test]
fn standalone_code_ignores_clicks_in_the_unused_part_of_a_wide_row() {
    struct Sample;
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(280.)).child(Typography::code("cargo test").selectable(true))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Sample);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    click_text(cx, 12., 8., 2);
    assert_copy(cx, "cargo");
    click_text(cx, 225., 8., 2);
    assert_copy(cx, "untouched");
}

#[test]
fn inline_code_keeps_pointer_and_keyboard_menus_on_the_text_after_reflow() {
    use crate::menu::context_menus;

    const CODE: &str = "cargo test --workspace";
    struct Page(f32);
    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(self.0))
                .child(Typography::code(CODE).selectable(true))
                .children(context_menus(window, cx))
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Page(280.));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    click_text(cx, 12., 8., 2);
    assert_copy(cx, "cargo");
    let focus = cx.update(|w, cx| w.focused(cx).unwrap());
    view.update(cx, |page, cx| {
        page.0 = 88.;
        cx.notify();
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(focus.is_focused(w));
        assert!(code_bounds(w, cx)[0].size.height.as_f32() > 30. * w.scale_factor());
    });
    press(cx, "shift-f10");
    cx.write_to_clipboard(ClipboardItem::new_string("untouched".into()));
    press(cx, "enter");
    assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("cargo"));

    press(cx, "escape");
    let at = point(px(12.), px(32.));
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    press(cx, "down");
    press(cx, "enter");
    cx.update(|w, _| assert!(focus.is_focused(w)));
    assert_copy(cx, CODE);
}

#[test]
fn identical_code_blocks_keep_separate_selections_by_call_site_or_explicit_text_id() {
    const CODE: &str = "let count = 1";
    struct Blocks;
    impl Render for Blocks {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(Typography::code(CODE).selectable(true).line_height(px(20.)))
                .child(Typography::code(CODE).selectable(true).line_height(px(20.)))
                .children(["first", "second"].map(|id| {
                    Typography::code(gpui::text!(id = id, CODE))
                        .selectable(true)
                        .line_height(px(20.))
                }))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Blocks);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        assert_eq!(nodes.values().filter(|n| n["aria"]["value"] == CODE).count(), 4);
    });
    for top in [0., 20., 40., 60.] {
        click_text(cx, 4., top + 8., 2);
        assert_copy(cx, "let");
        cx.update(|w, cx| {
            let selection: Background = cx.theme().text_selection.into();
            let quads = w.painted_quads();
            let mut painted = quads.iter().filter(|q| q.background == selection);
            assert_eq!(painted.next().unwrap().bounds.top().as_f32(), top * w.scale_factor());
            assert!(painted.next().is_none());
        });
    }
}

#[test]
fn highlights_preserve_an_accessible_text_label_when_selection_is_disabled() {
    const CODE: &str = "let x = 1";
    struct Sample;
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let keyword = gpui::HighlightStyle {
                underline: Some(gpui::UnderlineStyle {
                    thickness: px(1.),
                    ..Default::default()
                }),
                ..Default::default()
            };
            Typography::code(gpui::text!(CODE))
                .with_highlights([(0..3, keyword)])
                .selectable(false)
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Sample);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert_eq!(w.painted_underlines().len(), 1);
        assert_eq!(
            accessibility_nodes(w)
                .values()
                .filter(|n| n["aria"]["value"] == CODE)
                .count(),
            1
        );
    });
    click_text(cx, 4., 8., 2);
    assert_copy(cx, "untouched");
}
