use super::*;
use serde_json::Value;
use std::time::Duration;
use treen::gpui::{Modifiers, TestAppContext, VisualTestContext};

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

fn app() -> TestAppContext {
    let app = TestAppContext::single();
    app.update(|cx| {
        theme::init(cx);
        treen::base::bind_keys(cx);
    });
    app
}

fn nodes(cx: &mut VisualTestContext) -> Vec<Value> {
    cx.update(|w, cx| {
        redraw(w, cx);
        let tree: Value = serde_json::from_str(&w.debug_a11y_tree_json().unwrap()).unwrap();
        tree["nodes"]
            .as_object()
            .unwrap()
            .values()
            .map(|n| n["aria"].clone())
            .collect()
    })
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
