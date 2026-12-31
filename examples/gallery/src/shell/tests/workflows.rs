use super::*;
use std::time::Duration;
use treen::gpui::Modifiers;

#[test]
fn questionnaire_schema_errors_are_announced_in_the_affected_preview() {
    use crate::pages::questionnaire;
    use treen::{QuestionnaireChoice, QuestionnaireItem};

    let mut app = app();
    let (view, cx) = app.add_window_view(|w, cx| Gallery::new(Some(Component::Questionnaire), w, cx));
    cx.simulate_accessibility_activation();
    for items in [
        vec![
            QuestionnaireItem::new("feature", "A"),
            QuestionnaireItem::new("feature", "B"),
        ],
        vec![QuestionnaireItem::new("feature", "A").choices([("search", "A"), ("search", "B")])],
        vec![
            QuestionnaireItem::new("feature", "A")
                .required(true)
                .choices([QuestionnaireChoice::new("search", "A").disabled(true)]),
        ],
    ] {
        let message = cx.update(|_, cx| {
            view.update(cx, |gallery, cx| {
                let result = questionnaire::create(items, cx);
                let message = result.as_ref().unwrap_err().clone();
                gallery.examples.questionnaire_plan.take();
                gallery.examples.questionnaire_plan.set(result).unwrap();
                gallery.code_sections.clear();
                cx.notify();
                message
            })
        });
        assert!(message.contains("feature"));
        let tree = nodes(cx);
        assert!(
            tree.iter()
                .any(|n| n["role"] == "Alert" && n["label"] == message.as_str())
        );
        let project = crate::tr("project");
        assert!(
            tree.iter()
                .any(|n| n["role"] == "TextInput" && n["label"] == project.as_str())
        );
    }
}

#[test]
fn questionnaire_does_not_clear_a_draft_when_the_expected_answer_is_missing() {
    use treen::gpui::Focusable as _;
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        let item = treen::QuestionnaireItem::new("platforms", "Platforms").choices([("mac", "macOS")]);
        let state = crate::pages::questionnaire::create([item], cx).unwrap();
        view.update(cx, |gallery, cx| {
            gallery.examples.questionnaire_plan.set(Ok(state.clone())).unwrap();
            gallery.open(Some(Component::Questionnaire), w, cx);
        });
        redraw(w, cx);
        state.focus_handle(cx).focus(w, cx);
        press("a", w, cx);
        press("enter", w, cx);
        assert!(treen::notification_list(w, cx).is_some());
        assert_eq!(state.read(cx).answers(cx)[0].choices, ["mac"]);
    })
    .unwrap();
}

#[test]
fn questionnaire_preserves_answers_then_resets_after_saving() {
    use treen::gpui::Focusable as _;
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Questionnaire), w, cx));
        redraw(w, cx);
        let plan = view.read(cx).examples.questionnaire_plan.get().unwrap();
        let state = plan.as_ref().unwrap().clone();
        state.focus_handle(cx).focus(w, cx);
        press("b", w, cx);
        press("enter", w, cx);
        press("c", w, cx);
        press("a", w, cx);
        press("right", w, cx);
        assert_eq!(state.read(cx).progress(), (3, 3));
        let draft = state.read(cx).answers(cx);
        assert_eq!(draft[0].choices, ["history"]);
        assert_eq!(draft[1].choices, ["mac", "linux"]);
        press("a", w, cx);
        press("enter", w, cx);
        assert!(treen::notification_list(w, cx).is_some());
        assert_eq!(state.read(cx).progress(), (1, 3));
        assert!(state.read(cx).answers(cx).iter().all(|a| a.choices.is_empty()));
        assert!(state.focus_handle(cx).is_focused(w));
    })
    .unwrap();
}

#[test]
fn questionnaire_accepts_typing_immediately_after_next_and_on_return() {
    use treen::gpui::AppContext as _;
    use treen::{QuestionnaireChoice, QuestionnaireItem, QuestionnaireState};

    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        let items = [
            QuestionnaireItem::new("fruit", "Fruit")
                .required(true)
                .choices([QuestionnaireChoice::new("apple", "Apple").default_checked(true)]),
            QuestionnaireItem::new("reason", "Why?").required(true),
            QuestionnaireItem::new("colour", "Colour")
                .choices([("red", "Red")])
                .input("Other", ""),
        ];
        let state = cx.new(|cx| QuestionnaireState::new(items, cx).unwrap());
        view.update(cx, |gallery, cx| {
            gallery.examples.questionnaire_plan.set(Ok(state.clone())).unwrap();
            gallery.open(Some(Component::Questionnaire), w, cx);
        });
        redraw(w, cx);
        let detail = view.read(cx).detail.bounds();
        let next = w
            .painted_quads()
            .into_iter()
            .filter(|q| q.background.as_solid() == Some(cx.theme().primary))
            .map(|q| q.bounds.map(|p| px(p.as_f32() / w.scale_factor())))
            .find(|b| detail.contains(&b.center()) && b.size.height == cx.theme().controls().md.height)
            .expect("Next button in the live example");
        click(next.center(), w, cx);
        assert_eq!(state.read(cx).progress(), (2, 3));
        press("a", w, cx);
        assert_eq!(state.read(cx).answers(cx)[1].text.as_deref(), Some("a"));
        press("enter", w, cx);
        assert_eq!(state.read(cx).progress(), (3, 3));
        press("left", w, cx);
        press("b", w, cx);
        assert_eq!(state.read(cx).answers(cx)[1].text.as_deref(), Some("ab"));
        press("enter", w, cx);
        press("a", w, cx);
        assert_eq!(state.read(cx).answers(cx)[2].choices, ["red"]);
    })
    .unwrap();
}

#[test]
fn form_usage_input_is_clickable_away_from_the_center() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| {
            gallery.open(Some(Component::Form), w, cx);
            gallery.code_sections.clear();
        });
        redraw(w, cx);
        let center = preview_item(&view, 2, w, cx);
        w.blur(cx);
        click(center + point(px(100.), px(14.)), w, cx);
        assert!(w.focused(cx).is_some());
    })
    .unwrap();
}

#[test]
fn typography_commands_copy_without_the_surrounding_sentence() {
    let (mut app, handle, view) = gallery(size(px(880.), px(600.)));
    app.update_window(handle, |_, w, cx| {
        let page = Component::Typography;
        view.update(cx, |gallery, cx| {
            gallery.open(Some(page), w, cx);
            gallery.code_sections.clear();
        });
        redraw(w, cx);
        let index = page
            .variants()
            .iter()
            .position(|v| v.title == "examples.inline_code")
            .unwrap();
        let scroll = view.read(cx).detail.clone();
        let mac = cx.platform_info().is_mac();
        let copy = if mac { "cmd-c" } else { "ctrl-c" };
        for (item, command) in [(2, "cargo run -- Typography"), (index + 2, "cargo test --workspace")] {
            scroll.scroll_to_top_of_item(item);
            redraw(w, cx);
            let section = scroll.bounds_for_item(item).unwrap() + scroll.offset();
            let panel_top = section.top() + cx.theme().controls().sm.height + cx.theme().space().s12;
            let code = w
                .painted_quads()
                .into_iter()
                .filter(|q| q.background.as_solid() == Some(cx.theme().muted))
                .map(|q| q.bounds.map(|p| px(p.as_f32() / w.scale_factor())))
                .find(|bounds| bounds.top() > panel_top && section.contains(&bounds.center()))
                .expect("inline code background");
            let start = point(code.left() + cx.theme().space().s4 + px(5.), code.center().y);
            click_times(MouseButton::Left, start, 2, w, cx);
            press(copy, w, cx);
            assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("cargo"));
            press(if mac { "cmd-a" } else { "ctrl-a" }, w, cx);
            press(copy, w, cx);
            assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some(command));
        }
    })
    .unwrap();
}

#[test]
fn typography_preview_copies_the_command_with_both_paragraphs() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        let page = Component::Typography;
        view.update(cx, |gallery, cx| gallery.open(Some(page), w, cx));
        redraw(w, cx);
        let index = page
            .variants()
            .iter()
            .position(|v| v.title == "examples.selectable_text")
            .unwrap();
        let scroll = view.read(cx).detail.clone();
        scroll.scroll_to_top_of_item(index + 2);
        redraw(w, cx);
        let section = scroll.bounds_for_item(index + 2).unwrap() + scroll.offset();
        let space = cx.theme().space();
        let top = section.top() + cx.theme().controls().sm.height + space.s12 + space.s24;
        w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: point(section.left() + space.s24 + px(2.), top + px(10.)),
                click_count: 1,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: point(section.right() - space.s24, section.bottom() - space.s24 - px(10.)),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        press(if cx.platform_info().is_mac() { "cmd-c" } else { "ctrl-c" }, w, cx);
        let expected = format!(
            "{}\ncargo build --release\n{}",
            crate::tr("typography.build"),
            crate::tr("typography.output")
        );
        assert_eq!(cx.read_from_clipboard().and_then(|c| c.text()), Some(expected));
    })
    .unwrap();
}

#[test]
fn typography_edge_drag_reveals_the_rest_of_the_route_without_moving_the_page() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    let (page_scroll, start, end) = app
        .update_window(handle, |_, w, cx| {
            w.activate_window();
            let page = Component::Typography;
            view.update(cx, |gallery, cx| gallery.open(Some(page), w, cx));
            redraw(w, cx);
            let index = page
                .variants()
                .iter()
                .position(|v| v.title == "examples.drag_to_scroll")
                .unwrap();
            let scroll = view.read(cx).detail.clone();
            scroll.scroll_to_top_of_item(index + 2);
            redraw(w, cx);
            let section = scroll.bounds_for_item(index + 2).unwrap() + scroll.offset();
            let space = cx.theme().space();
            let top = section.top() + cx.theme().controls().sm.height + space.s12 + space.s24;
            (
                scroll,
                point(section.left() + space.s24 + px(2.), top + px(10.)),
                point(section.right() - space.s24 - px(30.), top + px(119.)),
            )
        })
        .unwrap();
    app.run_until_parked();
    let initial_offset = page_scroll.offset();
    app.update_window(handle, |_, w, cx| {
        w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: start,
                click_count: 1,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            gpui::MouseMoveEvent {
                pressed_button: Some(MouseButton::Left),
                position: end,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    for _ in 0..10 {
        app.advance_clock(Duration::from_millis(16));
        app.update_window(handle, |_, w, cx| {
            w.simulate_next_frame(cx);
            redraw(w, cx);
        })
        .unwrap();
    }
    app.update_window(handle, |_, w, cx| {
        w.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: end,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        press(if cx.platform_info().is_mac() { "cmd-c" } else { "ctrl-c" }, w, cx);
        assert_eq!(
            cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
            Some(crate::tr("typography.walk").as_str())
        );
        assert_eq!(page_scroll.offset(), initial_offset);
    })
    .unwrap();
}

#[test]
fn typography_scale_exposes_all_six_heading_levels() {
    let mut app = app();
    let page = Component::Typography;
    let (view, cx) = app.add_window_view(|w, cx| Gallery::new(Some(page), w, cx));
    cx.simulate_accessibility_activation();
    let index = page
        .variants()
        .iter()
        .position(|v| v.title == "examples.type_scale")
        .unwrap();
    cx.update(|w, cx| {
        preview(&view, index, w, cx);
    });
    let tree = nodes(cx);
    let mut levels: Vec<_> = tree
        .iter()
        .filter(|node| node["role"] == "Heading" && node["label"].as_str().is_some_and(|label| !label.is_empty()))
        .map(|node| node["level"].as_u64().unwrap())
        .collect();
    levels.sort_unstable();
    assert_eq!(levels, [1, 2, 3, 4, 5, 6]);
}

#[test]
fn code_panel_copies_the_selection_and_the_toolbar_copies_the_whole_snippet() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        let page = Component::Textarea;
        view.update(cx, |gallery, cx| gallery.open(Some(page), w, cx));
        redraw(w, cx);
        let source = (page.usage().code)(&view.read(cx).examples);
        let scroll = view.read(cx).detail.clone();
        let usage = scroll.bounds_for_item(2).unwrap() + scroll.offset();
        let t = cx.theme();
        let toolbar = t.controls().sm.height;
        let first_line = usage.top() + toolbar + t.space().s12 + t.space().s16 + px(8.);
        let position = point(usage.left() + t.space().s24 + px(6.), first_line);
        let sample = position.scale(w.scale_factor());
        assert!(
            !w.painted_quads()
                .iter()
                .any(|q| { q.bounds.contains(&sample) && q.background.as_solid() == Some(t.muted) }),
            "source panels should not have a second inline code background"
        );
        click_times(MouseButton::Left, position, 2, w, cx);
        press(if cx.platform_info().is_mac() { "cmd-c" } else { "ctrl-c" }, w, cx);
        assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("use"));

        click(point(usage.right() - px(12.), usage.top() + toolbar / 2.), w, cx);
        assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some(source));
    })
    .unwrap();
}

#[test]
fn copy_returns_the_runnable_source_for_each_page_example() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    for (page, file) in [
        (Component::Chart, include_str!("../../pages/chart/example.rs")),
        (Component::Resizable, include_str!("../../pages/resizable/example.rs")),
        (Component::Form, include_str!("../../pages/form/example.rs")),
        (Component::Table, include_str!("../../pages/table/example.rs")),
        (Component::Select, include_str!("../../pages/select/example.rs")),
        (Component::Switch, include_str!("../../pages/switch/example.rs")),
        (
            Component::DatePicker,
            include_str!("../../pages/date_picker/example.rs"),
        ),
    ] {
        app.update_window(handle, |_, w, cx| {
            view.update(cx, |gallery, cx| gallery.open(Some(page), w, cx));
            redraw(w, cx);
            let index = page.variants().iter().position(|v| v.standalone).unwrap();
            let row = if index == 0 { 1 } else { index + 2 };
            let scroll = view.read(cx).detail.clone();
            scroll.scroll_to_top_of_item(row);
            redraw(w, cx);
            let bounds = scroll.bounds_for_item(row).unwrap();
            let copy = point(
                bounds.right() - px(12.),
                bounds.top() + cx.theme().controls().sm.height / 2.,
            ) + scroll.offset();
            assert!(scroll.bounds().contains(&copy));
            click(copy, w, cx);
            assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), file, "{page:?}");
            if page == Component::DatePicker {
                for variant in page.variants().iter().take(3).chain([page.usage()]) {
                    let snippet = (variant.code)(&view.read(cx).examples);
                    assert!(snippet.contains(".on_select(") && snippet.contains("selected.update("));
                }
            }
        })
        .unwrap();
    }
}

fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(700));
    cx.run_until_parked();
}

#[test]
fn dashboard_updates_desktop_visits_and_keeps_mobile_data() {
    let mut app = app();
    let (_, cx) = app.add_window_view(crate::pages::chart::example::Dashboard::new);
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let next_chart = |cx: &mut VisualTestContext, last: &str| {
        cx.update(|w, cx| {
            w.focus_next(cx);
            press("end", w, cx);
        });
        let tree = nodes(cx);
        assert!(
            tree.iter().any(|node| {
                node["role"] == "ListItem" && node["label"].as_str().is_some_and(|text| text.ends_with(last))
            }),
            "{tree:?}"
        );
    };
    next_chart(cx, "214");
    next_chart(cx, "140");
    cx.update(|w, cx| {
        w.focus_next(cx);
        press("enter", w, cx);
    });
    next_chart(cx, "362");
    next_chart(cx, "140");
}

#[test]
fn field_previews_expose_the_visible_name_to_assistive_technology() {
    let mut app = app();
    let (view, cx) = app.add_window_view(|window, cx| Gallery::new(None, window, cx));
    cx.simulate_accessibility_activation();
    for (page, role, key) in [
        (Component::Input, "TextInput", "title"),
        (Component::Textarea, "MultilineTextInput", "notes_label"),
        (Component::Textarea, "MultilineTextInput", "release_notes"),
        (Component::NumberInput, "SpinButton", "quantity"),
        (Component::NumberInput, "SpinButton", "backup_days"),
        (Component::DatePicker, "ComboBox", "delivery_date"),
        (Component::Checkbox, "CheckBox", "notify_team"),
        (Component::Switch, "Switch", "auto_sync"),
    ] {
        cx.update(|w, cx| view.update(cx, |gallery, cx| gallery.open(Some(page), w, cx)));
        let label = crate::tr(key);
        let tree = nodes(cx);
        assert!(
            tree.iter()
                .any(|node| node["role"] == role && node["label"] == label.as_ref()),
            "{page:?} should expose {label} as its {role} name"
        );
    }
}

#[test]
fn button_demo_matches_the_text_and_icon_buttons_in_its_snippet() {
    let mut app = app();
    let (view, cx) = app.add_window_view(|w, cx| Gallery::new(Some(Component::Button), w, cx));
    cx.simulate_accessibility_activation();
    let tree = nodes(cx);
    let snippet = cx.update(|_, cx| (Component::Button.variants()[0].code)(&view.read(cx).examples));
    assert_eq!(snippet.matches("Button::new(").count(), 2);
    assert!(snippet.contains("IconName::ArrowUp"));
    for key in ["names.button", "submit"] {
        let label = crate::tr(key);
        assert!(
            tree.iter()
                .any(|n| n["role"] == "Button" && n["label"] == label.as_ref())
        );
        assert!(snippet.contains(label.as_ref()));
    }
}

#[test]
fn vertical_button_group_can_zoom_to_a_limit_and_reset() {
    let (mut app, handle, view) = gallery(size(px(1000.), px(720.)));
    app.update_window(handle, |_, w, cx| {
        let page = Component::ButtonGroup;
        view.update(cx, |gallery, cx| gallery.open(Some(page), w, cx));
        redraw(w, cx);
        let index = page
            .variants()
            .iter()
            .position(|v| v.title == "examples.vertical_group")
            .unwrap();
        let reset = preview(&view, index, w, cx);
        let step = point(px(0.), cx.theme().controls().md.height);
        for expected in [125, 150, 175, 200, 200] {
            click(reset - step, w, cx);
            redraw(w, cx);
            assert_eq!(view.read(cx).examples.zoom_percent, expected);
        }
        click(reset + step, w, cx);
        redraw(w, cx);
        assert_eq!(view.read(cx).examples.zoom_percent, 175);
        click(reset, w, cx);
        assert_eq!(view.read(cx).examples.zoom_percent, 100);
    })
    .unwrap();
}

#[test]
fn split_button_copies_the_default_link_and_opens_formats_independently() {
    let (mut app, handle, view) = gallery(size(px(1000.), px(720.)));
    app.update_window(handle, |_, w, cx| {
        let page = Component::ButtonGroup;
        view.update(cx, |gallery, cx| gallery.open(Some(page), w, cx));
        redraw(w, cx);
        let index = page
            .variants()
            .iter()
            .position(|v| v.title == "examples.split_button")
            .unwrap();
        let center = preview(&view, index, w, cx);
        let size = cx.theme().controls().md.height;
        let action = w
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.background.as_solid() == Some(cx.theme().primary))
            .map(|quad| quad.bounds.map(|p| px(p.as_f32() / w.scale_factor())))
            .find(|bounds| bounds.contains(&center))
            .expect("the main action spans the center of the group");
        click(action.center(), w, cx);
        redraw(w, cx);
        let url = "https://github.com/wekor/treen";
        assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), url);
        click(point(action.right() + size / 2., center.y), w, cx);
        redraw(w, cx);
        press("down", w, cx);
        press("enter", w, cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().unwrap(),
            format!("[Treen]({url})")
        );
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let trigger = w.focused(cx).expect("focus returns to the format trigger");
        press("enter", w, cx);
        assert!(!trigger.is_focused(w));
        press("escape", w, cx);
        assert!(trigger.is_focused(w));
    })
    .unwrap();
}

#[test]
fn empty_preview_can_add_a_sample_and_remove_it_with_the_keyboard() {
    let mut app = app();
    let (view, cx) = app.add_window_view(|window, cx| Gallery::new(Some(Component::Empty), window, cx));
    cx.simulate_accessibility_activation();
    let has_action = |cx: &mut VisualTestContext, key| {
        let label = crate::tr(key);
        nodes(cx)
            .iter()
            .any(|n| n["role"] == "Button" && n["label"] == label.as_ref())
    };
    let index = Component::Empty
        .variants()
        .iter()
        .position(|v| v.title == "examples.with_action")
        .unwrap();
    cx.update(|w, cx| {
        preview(&view, index, w, cx);
    });
    assert!(has_action(cx, "add_sample"));
    cx.update(|w, cx| {
        let scroll = &view.read(cx).detail;
        let toolbar = scroll.bounds_for_item(index + 2).unwrap() + scroll.offset();
        click(point(toolbar.right() - px(118.), toolbar.top() + px(14.)), w, cx);
        redraw(w, cx);
        // Move from the selected Preview tab through Copy to the sample action.
        w.focus_next(cx);
        w.focus_next(cx);
        press("space", w, cx);
    });
    assert!(has_action(cx, "remove_sample"));
    cx.update(|w, cx| press("space", w, cx));
    assert!(has_action(cx, "add_sample"));
}

#[test]
fn every_preview_page_builds_an_accessibility_tree_after_activation() {
    let mut app = app();
    let (view, cx) = app.add_window_view(|window, cx| Gallery::new(None, window, cx));
    cx.update(redraw);
    cx.simulate_accessibility_activation();
    assert!(!nodes(cx).is_empty());

    for &page in Component::ALL {
        cx.update(|w, cx| {
            view.update(cx, |gallery, cx| {
                gallery.open(Some(page), w, cx);
                gallery.code_sections.clear();
            });
        });
        let tree = nodes(cx);
        // Each variant and the usage example have their own preview/code switch.
        for label in [crate::tr("preview"), crate::tr("code")] {
            let count = tree
                .iter()
                .filter(|node| node["role"] == "Tab" && node["label"] == label.as_ref())
                .count();
            assert_eq!(count, page.variants().len() + 1, "{page:?} {label}");
        }
    }
}

#[test]
fn link_usage_opens_the_displayed_destination_only_on_activation() {
    let mut app = app();
    let (view, cx) = app.add_window_view(|window, cx| {
        let mut gallery = Gallery::new(Some(Component::Link), window, cx);
        gallery.code_sections.clear();
        gallery
    });
    assert!(cx.opened_url().is_none());
    let disabled = cx.update(|window, cx| preview(&view, 2, window, cx));
    cx.simulate_click(disabled, Modifiers::default());
    assert!(cx.opened_url().is_none());
    let position = cx.update(|window, cx| preview_item(&view, 2, window, cx));
    cx.simulate_click(position, Modifiers::default());
    assert_eq!(cx.opened_url().as_deref(), Some("https://docs.rs/gpui"));
}

#[test]
fn submission_validates_preserves_the_draft_and_retries() {
    let mut app = app();
    let (_, cx) = app.add_window_view(crate::pages::form::example::ProjectForm::new);
    cx.simulate_accessibility_activation();
    nodes(cx);
    cx.simulate_click(point(px(45.), px(40.)), Modifiers::default());
    cx.update(|w, cx| press("enter", w, cx));
    let invalid = nodes(cx);
    assert!(
        invalid.iter().any(|a| a["description"] == "请填写项目名称"),
        "{invalid:?}"
    );
    cx.simulate_input("demo");
    assert!(!nodes(cx).iter().any(|a| a["description"] == "请填写项目名称"));
    cx.update(|w, cx| press("enter", w, cx));
    settle(cx);
    let failed = nodes(cx);
    assert!(failed.iter().any(|a| a["label"] == "重试"), "{failed:?}");
    cx.update(|w, cx| press("enter", w, cx));
    settle(cx);
    let saved = nodes(cx);
    assert!(saved.iter().any(|a| a["label"] == "保存"), "{saved:?}");
    assert!(saved.iter().any(|a| a["value"] == "demo"));
}

#[test]
fn options_load_and_support_keyboard_selection_and_restore() {
    let mut app = app();
    let (_, cx) = app.add_window_view(crate::pages::select::example::Teams::new);
    cx.simulate_accessibility_activation();
    nodes(cx);
    settle(cx);
    let loaded = nodes(cx);
    assert!(loaded.iter().any(|a| a["value"] == "设计, 研发"), "{loaded:?}");
    cx.simulate_click(point(px(45.), px(40.)), Modifiers::default());
    let open = nodes(cx);
    assert!(open.iter().any(|a| a["label"] == "产品"), "{open:?}");
    cx.update(|w, cx| {
        press("home", w, cx);
        press("enter", w, cx);
        press("escape", w, cx);
    });
    let changed = nodes(cx);
    assert!(!changed.iter().any(|a| a["value"] == "设计, 研发"), "{changed:?}");
    let restore = cx.update(|w, cx| button_bounds(theme::ActiveTheme::theme(cx).primary, w, cx).center());
    cx.simulate_click(restore, Modifiers::default());
    assert!(nodes(cx).iter().any(|a| a["value"] == "设计, 研发"));
}

#[test]
fn async_table_search_can_return_no_rows() {
    let mut app = app();
    let (_, cx) = app.add_window_view(crate::pages::table::example::Files::new);
    cx.simulate_accessibility_activation();
    nodes(cx);
    settle(cx);
    let loaded = nodes(cx);
    assert!(loaded.iter().any(|a| a["row_count"] == 5), "{loaded:?}");
    cx.simulate_click(point(px(60.), px(16.)), Modifiers::default());
    cx.simulate_input("03");
    settle(cx);
    let result = nodes(cx);
    assert!(result.iter().any(|a| a["row_count"] == 2), "{result:?}");
    cx.simulate_input("x");
    settle(cx);
    let empty = nodes(cx);
    assert!(
        !empty.iter().any(|a| a["row_count"].as_u64().unwrap_or(0) > 1),
        "{empty:?}"
    );
}

#[test]
fn reader_keeps_the_slider_value_when_sections_close_and_reopen() {
    let mut app = app();
    let (_, cx) = app.add_window_view(crate::pages::resizable::example::Reader::new);
    cx.simulate_accessibility_activation();
    let slider_value = |cx: &mut VisualTestContext| {
        nodes(cx)
            .into_iter()
            .find(|n| n["role"] == "Slider")
            .and_then(|n| n["numeric_value"].as_f64())
    };
    assert_eq!(slider_value(cx), Some(18.));
    cx.update(|w, cx| {
        w.focus_next(cx);
        w.focus_next(cx);
        press("right", w, cx);
    });
    assert_eq!(slider_value(cx), Some(19.));
    cx.update(|w, cx| {
        w.focus_prev(cx);
        press("down", w, cx);
        press("enter", w, cx);
    });
    assert_eq!(slider_value(cx), None);
    cx.update(|w, cx| {
        press("up", w, cx);
        press("enter", w, cx);
    });
    assert_eq!(slider_value(cx), Some(19.));
    cx.update(|w, cx| {
        w.focus_next(cx);
        w.focus_next(cx);
        w.focus_next(cx);
        press("space", w, cx);
    });
    let tree = nodes(cx);
    assert_eq!(tree.iter().filter(|node| node["role"] == "Region").count(), 1);
    assert!(
        tree.iter()
            .any(|node| node["role"] == "Splitter" && node["numeric_value"] == 200.)
    );
}
