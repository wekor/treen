use super::*;
use treen::theme::StatusColor;

#[test]
fn invalid_gallery_theme_uses_the_default_or_preserves_the_active_theme() {
    let app = TestAppContext::single();
    app.update(|cx| {
        super::super::apply_theme_config("{", cx);
        assert!(cx.has_global::<theme::Theme>());
        assert!(!cx.theme().is_dark());
        super::super::apply_gallery_theme(theme::ThemeAppearance::Dark, cx);
        super::super::apply_theme_config("{", cx);
        assert!(cx.theme().is_dark());
    });
}

#[test]
fn applying_a_theme_rescales_an_open_window_without_replacing_its_root() {
    use theme::ActiveTheme as _;

    let (mut app, window) = open_gallery(size(px(1140.), px(780.)));
    let root = window.entity(&app).unwrap();
    let view = window.read_with(&app, |root, _| root.content().clone()).unwrap();
    app.update_window(window.into(), |_, w, cx| {
        let original = cx.theme().clone();
        let size = w.rem_size();
        let reading = serde_json::json!({
            "name": "Reading",
            "mode": "dark",
            "tokens": { "font": { "size": 18 } }
        });
        theme::apply(reading, cx).unwrap();
        redraw(w, cx);
        assert_eq!(cx.theme().name(), "Reading");
        assert!(cx.theme().is_dark());
        assert_eq!(w.rem_size(), px(18.));
        theme::apply(original, cx).unwrap();
        redraw(w, cx);
        assert_eq!(w.rem_size(), size);
    })
    .unwrap();
    assert_eq!(window.entity(&app).unwrap(), root);
    window
        .read_with(&app, |root, _| assert_eq!(root.content(), &view))
        .unwrap();
}

#[test]
fn tab_enters_the_window_and_reverses_from_the_next_control() {
    use treen::gpui::Focusable as _;

    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        let search = view.read(cx).search.focus_handle(cx);
        w.blur(cx);
        redraw(w, cx);
        press("ctrl-tab", w, cx);
        assert!(w.focused(cx).is_none());
        press("tab", w, cx);
        assert!(search.is_focused(w));
        press("tab", w, cx);
        assert!(w.focused(cx).is_some() && !search.is_focused(w));
        press("shift-tab", w, cx);
        assert!(search.is_focused(w));
        w.blur(cx);
        redraw(w, cx);
        press("shift-tab", w, cx);
        assert!(w.focused(cx).is_some() && !search.is_focused(w));
        press("tab", w, cx);
        assert!(search.is_focused(w));
    })
    .unwrap();
}

#[test]
fn overview_opens_the_page_before_buttons_become_interactive() {
    use theme::ActiveTheme as _;

    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        assert_eq!(view.read(cx).page, None);
        let bounds = view.read(cx).overview.bounds();
        // The unfiltered overview at this width has three columns in catalog order.
        let index = Component::Button as usize;
        let column = (bounds.size.width - px(48.)) / 3.;
        let x = bounds.center().x + column * ((index % 3) as f32 - 1.);
        let y = bounds.top() + px(68. + 190. * (index / 3) as f32);
        click(point(x, y), w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert_eq!(view.read(cx).page, Some(Component::Button));
        assert!(treen::notification_list(w, cx).is_none());
        preview(&view, 1, w, cx);
        let destructive = button_bounds(cx.theme().status(StatusColor::Destructive).soft, w, cx);
        click(destructive.center(), w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        let snippet = Component::Button.variants()[1].code;
        assert!(snippet(&view.read(cx).examples).contains(".destructive()"));
        assert!(treen::notification_list(w, cx).is_none());
        let nav = view.read(cx).nav.list_state().unwrap();
        click(nav.bounds_for_item(Component::Alert as usize).unwrap().center(), w, cx);
    })
    .unwrap();
    app.update(|cx| assert_eq!(view.read(cx).page, Some(Component::Alert)));
}

#[test]
fn preview_code_and_copy_are_scoped_to_their_own_section() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Button), w, cx));
        redraw(w, cx);
        let scroll = view.read(cx).detail.clone();
        let half_height = cx.theme().controls().sm.height / 2.;
        let toolbar = |index| {
            let row = scroll.bounds_for_item(index).unwrap();
            (row.left(), row.right(), row.top() + scroll.offset().y + half_height)
        };
        let (left, right, top) = toolbar(1);
        assert_eq!(view.read(cx).code_sections, [1].into());
        click(point(left + px(92.), top), w, cx);
        redraw(w, cx);
        assert_eq!(view.read(cx).code_sections, [0, 1].into());
        click(point(right - px(12.), top), w, cx);
        redraw(w, cx);
        let snippet = (Component::Button.variants()[0].code)(&view.read(cx).examples);
        assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), snippet);

        let (_, right, top) = toolbar(2);
        assert!(scroll.bounds().contains(&point(right - px(12.), top)));
        click(point(right - px(12.), top), w, cx);
        redraw(w, cx);
        let usage = (Component::Button.usage().code)(&view.read(cx).examples);
        assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), usage);
        click(point(right - px(118.), top), w, cx);
        redraw(w, cx);
        assert_eq!(view.read(cx).code_sections, [0].into());
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Switch), w, cx));
        redraw(w, cx);
        assert_eq!(view.read(cx).code_sections, [1].into());
    })
    .unwrap();
}

#[test]
fn every_page_supports_all_previews_and_all_code_at_once() {
    let (mut app, handle, view) = gallery(size(px(880.), px(600.)));
    for &page in Component::ALL {
        app.update_window(handle, |_, w, cx| {
            view.update(cx, |gallery, cx| {
                gallery.open(Some(page), w, cx);
                gallery.code_sections.clear();
            });
            redraw(w, cx);
            let count = page.variants().len() + 1;
            view.update(cx, |gallery, cx| {
                for example in page.variants().iter().chain([page.usage()]) {
                    assert!(
                        !(example.code)(&gallery.examples).trim().is_empty(),
                        "{page:?} {}",
                        example.title
                    );
                }
                gallery.code_sections.extend(0..count);
                cx.notify();
            });
            redraw(w, cx);
            let scroll = &view.read(cx).detail;
            for i in 1..=count {
                let previous = scroll.bounds_for_item(i - 1).unwrap();
                let current = scroll.bounds_for_item(i).unwrap();
                assert!(current.top() >= previous.bottom(), "{page:?} section {i}");
                assert!(current.size.height > cx.theme().controls().sm.height);
            }
        })
        .unwrap();
    }
}

#[test]
fn dark_mode_switch_keeps_the_open_page_and_example_state() {
    use theme::ActiveTheme as _;

    let (mut app, handle, view) = gallery(size(px(880.), px(600.)));
    app.update_window(handle, |_, window, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Input), window, cx));
        redraw(window, cx);
        let input = view.read(cx).examples.inputs[0].get().unwrap().clone();
        let original = cx.theme().background;
        // The switch is right-aligned in the fixed sidebar footer.
        let position = point(
            view.read(cx).sidebar_width(window, cx) - px(32.),
            window.viewport_size().height - px(24.),
        );
        for dark in [true, false] {
            click(position, window, cx);
            redraw(window, cx);
            assert_eq!(cx.theme().is_dark(), dark);
            assert_eq!(cx.theme().background != original, dark);
            let brand = theme::ColorName::Violet.scale(if dark { 300 } else { 700 });
            assert_eq!(cx.theme().color("brand"), Some(brand));
            assert_eq!(view.read(cx).page, Some(Component::Input));
            assert_eq!(view.read(cx).examples.inputs[0].get().unwrap(), &input);
        }
    })
    .unwrap();
}

#[test]
fn all_pages_render_at_minimum_size_and_keep_the_active_item_in_view() {
    use theme::{ThemeAppearance, ThemeConfig};

    let (mut app, handle, view) = gallery(size(px(880.), px(600.)));
    for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
        app.update(|cx| ThemeConfig::for_mode(mode).resolve().unwrap().install(cx));
        for &component in Component::ALL {
            assert!(component.variants().len() >= 2);
            app.update_window(handle, |_, w, cx| {
                view.update(cx, |gallery, cx| gallery.open(Some(component), w, cx));
                redraw(w, cx);
                let nav = view.read(cx).nav.list_state().unwrap();
                let row = nav.bounds_for_item(component as usize).unwrap();
                assert!(
                    nav.viewport_bounds().contains(&row.center()),
                    "{component:?} in {mode:?}"
                );
            })
            .unwrap();
        }
    }
}

#[test]
fn catalog_scrolls_to_the_initial_page_and_resets_after_empty_search() {
    let mut app = app();
    let (view, cx) = app.add_window_view(|w, cx| Gallery::new(Some(Component::VirtualList), w, cx));
    cx.simulate_accessibility_activation();
    let active = nodes(cx);
    let selected = active
        .iter()
        .find(|node| node["selected"] == true && node["label"] == "Virtual List")
        .unwrap();
    assert_eq!(selected["position_in_set"], Component::ALL.len());
    assert_eq!(selected["size_of_set"], Component::ALL.len());
    assert!(
        !active
            .iter()
            .any(|node| node["label"] == "Accordion" && node["position_in_set"] == 1)
    );

    let set_query = |text: &str, w: &mut Window, cx: &mut App| {
        let search = view.read(cx).search.clone();
        search.update(cx, |s, cx| {
            s.focus(w, cx);
            s.replace_all(text, w, cx);
        });
    };
    cx.update(|w, cx| set_query("zzz", w, cx));
    cx.update(|w, cx| {
        redraw(w, cx);
        let list = view.read(cx).nav.list_state().unwrap();
        assert_eq!(list.item_count(), 0);
        press("enter", w, cx);
        assert_eq!(view.read(cx).page, None);
        set_query("", w, cx);
    });
    cx.update(|w, cx| {
        redraw(w, cx);
        let list = view.read(cx).nav.list_state().unwrap();
        assert_eq!(list.item_count(), Component::ALL.len());
        assert_eq!(list.logical_scroll_top().item_ix, 0);
        assert_eq!(list.scroll_px_offset_for_scrollbar().y, px(0.));
    });
}

#[test]
fn filtered_navigation_opens_with_enter_and_all_components_clears_search() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        let search = view.read(cx).search.clone();
        search.update(cx, |input, cx| {
            input.focus(w, cx);
            input.replace_all("alert", w, cx);
        });
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert_eq!(view.read(cx).filtered, [Component::Alert, Component::AlertDialog]);
        w.dispatch_keystroke(
            gpui::Keystroke::parse_with_os("enter", cx.platform_info().os).unwrap(),
            cx,
        );
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert_eq!(view.read(cx).page, Some(Component::Alert));
        let nav = view.read(cx).nav.list_state().unwrap().viewport_bounds();
        click(point(nav.center().x, nav.top() - px(42.)), w, cx);
    })
    .unwrap();
    app.update(|cx| {
        assert_eq!(view.read(cx).page, None);
        assert_eq!(view.read(cx).filtered, Component::ALL);
        assert!(view.read(cx).search.read(cx).value().is_empty());
    });
}

#[test]
fn sidebar_hover_tracks_the_installed_theme_in_both_layouts() {
    let (mut app, handle, view) = gallery(size(px(880.), px(600.)));
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        for collapsed in [false, true] {
            view.update(cx, |gallery, _| gallery.sidebar_collapsed = collapsed);
            redraw(w, cx);
            // A width change invalidates GPUI's row measurements until the next layout.
            let bounds = view.read(cx).nav.list_state().unwrap().viewport_bounds();
            let at = point(bounds.center().x, bounds.top() + cx.theme().controls().md.height / 2.);
            w.simulate_mouse_move(at, cx);
            for custom in [false, true, false] {
                let mut config = if custom {
                    theme::ThemeConfig::from_json(r##"{"colors":{"sidebar-hover":"#e0e7ff"}}"##).unwrap()
                } else {
                    theme::ThemeConfig::default()
                };
                config.colors.sidebar_accent = config.colors.success;
                config.resolve().unwrap().install(cx);
                redraw(w, cx);
                let fill = if custom {
                    cx.theme().color("sidebar-hover").unwrap()
                } else {
                    cx.theme().sidebar_accent
                };
                assert!(w.painted_quads().iter().any(|q| {
                    q.background.as_solid() == Some(fill)
                        && q.bounds.map(|p| px(p.as_f32() / w.scale_factor())).contains(&at)
                }));
                assert!(view.read(cx).page.is_none());
            }
        }
    })
    .unwrap();
}

#[test]
fn sidebar_keyboard_navigation_survives_collapse_activation_and_reopening() {
    let (mut app, handle, view) = gallery(size(px(880.), px(600.)));
    app.update_window(handle, |_, w, cx| {
        w.blur(cx);
        // Search, toggle, all components, then a single stop for the destinations.
        press("tab", w, cx);
        press("tab", w, cx);
        press("space", w, cx);
        assert!(view.read(cx).sidebar_collapsed);
        assert_eq!(view.read(cx).sidebar_width(w, cx), treen::Sidebar::COLLAPSED_WIDTH);
        press("tab", w, cx);
        press("tab", w, cx);
        press("end", w, cx);
        let last = Component::ALL.len() - 1;
        let nav = view.read(cx).nav.list_state().unwrap();
        let last_visible = || {
            nav.viewport_bounds()
                .contains(&nav.bounds_for_item(last).unwrap().center())
        };
        assert!(last_visible());
        assert!(view.read(cx).page.is_none());
        press("enter", w, cx);
        assert_eq!(view.read(cx).page, Some(Component::ALL[last]));
        press("up", w, cx);
        press("space", w, cx);
        assert_eq!(view.read(cx).page, Some(Component::ALL[last - 1]));
        press("shift-tab", w, cx);
        press("shift-tab", w, cx);
        press("enter", w, cx);
        assert!(!view.read(cx).sidebar_collapsed);
        assert_eq!(view.read(cx).page, Some(Component::ALL[last - 1]));
        assert!(
            nav.viewport_bounds()
                .contains(&nav.bounds_for_item(last - 1).unwrap().center())
        );
    })
    .unwrap();
}

#[test]
fn sidebar_keeps_the_query_and_uses_filtered_indices_in_both_layouts() {
    use treen::gpui::Focusable as _;

    let (mut app, handle, view) = gallery(size(px(880.), px(600.)));
    app.update_window(handle, |_, w, cx| {
        view.read(cx).search.clone().update(cx, |field, cx| {
            field.focus(w, cx);
            field.replace_all("alert", w, cx);
        });
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let search = view.read(cx).search.clone();
        assert!(search.focus_handle(cx).is_focused(w));
        let nav = view.read(cx).nav.list_state().unwrap();
        assert!(nav.bounds_for_item(2).is_none());
        // A nonempty search adds a keyboard-accessible clear button.
        press("tab", w, cx);
        press("tab", w, cx);
        press("enter", w, cx);
        assert!(view.read(cx).sidebar_collapsed);
    })
    .unwrap();
    app.advance_clock(theme::Motion::default().duration_panel);
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let nav = view.read(cx).nav.list_state().unwrap();
        let search = view.read(cx).search.clone();
        assert!(nav.viewport_bounds().size.width <= cx.theme().controls().md.height);
        click(nav.bounds_for_item(1).unwrap().center(), w, cx);
        redraw(w, cx);
        assert_eq!(view.read(cx).page, Some(Component::AlertDialog));
        assert_eq!(search.read(cx).value().as_ref(), "alert");
        assert_eq!(view.read(cx).filtered, [Component::Alert, Component::AlertDialog]);
        let top = nav.viewport_bounds().top();
        click(point(nav.viewport_bounds().center().x, top - px(30.)), w, cx);
    })
    .unwrap();
    app.update(|cx| {
        assert_eq!(view.read(cx).page, None);
        assert!(view.read(cx).search.read(cx).value().is_empty());
        assert_eq!(view.read(cx).filtered, Component::ALL);
    });
}

#[test]
fn nested_sidebar_preview_opens_pages_and_folds_branches_independently() {
    let (mut app, window, view) = gallery(size(px(880.), px(600.)));
    app.update_window(window, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Sidebar), w, cx));
        redraw(w, cx);
        let index = Component::Sidebar
            .variants()
            .iter()
            .position(|v| v.title == "examples.nested")
            .unwrap();
        let center = preview(&view, index, w, cx);
        click(center, w, cx);
        redraw(w, cx);
        assert_eq!(view.read(cx).examples.nested_page, "video");
        press("left", w, cx);
        press("left", w, cx);
        assert_eq!(view.read(cx).examples.nested_page, "video");
        press("enter", w, cx);
        assert_eq!(view.read(cx).examples.nested_page, "files");
        press("down", w, cx);
        press("space", w, cx);
        assert_eq!(view.read(cx).examples.nested_page, "report");
        assert!(!view.read(cx).examples.sidebar_guides);
        press("tab", w, cx);
        press("space", w, cx);
        assert!(view.read(cx).examples.sidebar_guides);
        assert_eq!(view.read(cx).examples.nested_page, "report");
        assert_eq!(view.read(cx).page, Some(Component::Sidebar));
    })
    .unwrap();
}

#[test]
fn long_sidebar_preview_keeps_focus_and_selection_separate_from_the_catalog() {
    let (mut app, window, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(window, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Sidebar), w, cx));
        redraw(w, cx);
        let center = preview(&view, 3, w, cx);
        click(center, w, cx);
        redraw(w, cx);
        let clicked = view.read(cx).examples.active_project;
        assert!((1..5).contains(&clicked), "{clicked}");
        press("end", w, cx);
        assert_eq!(view.read(cx).examples.active_project, clicked);
        press("enter", w, cx);
        assert_eq!(view.read(cx).examples.active_project, 499);
        let outer = view.read(cx).detail.offset();
        w.dispatch_event(
            gpui::ScrollEvent {
                position: center,
                delta: gpui::ScrollDelta::Pixels(point(px(0.), px(220.))),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        redraw(w, cx);
        assert_eq!(view.read(cx).detail.offset(), outer);
        press("home", w, cx);
        press("space", w, cx);
        assert_eq!(view.read(cx).examples.active_project, 0);
    })
    .unwrap();
}

#[test]
fn sidebar_restores_the_user_width_after_a_collapse_cycle() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        let position = |x| point(px(x), px(250.));
        w.dispatch_event(
            MouseDownEvent {
                position: position(f32::from(treen::Sidebar::DEFAULT_WIDTH)),
                button: MouseButton::Left,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            gpui::MouseMoveEvent {
                position: position(308.),
                pressed_button: Some(MouseButton::Left),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            MouseUpEvent {
                position: position(308.),
                button: MouseButton::Left,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        redraw(w, cx);
        assert_eq!(view.read(cx).sidebar_width(w, cx), px(308.));
        for (collapsed, width) in [(true, 48.), (false, 308.)] {
            view.update(cx, |gallery, cx| {
                gallery.sidebar_collapsed = collapsed;
                cx.notify();
            });
            redraw(w, cx);
            assert_eq!(view.read(cx).sidebar_width(w, cx), px(width));
            assert_eq!(view.read(cx).overview.bounds().left(), px(width));
        }
    })
    .unwrap();
}
