use super::*;
use treen::theme::StatusColor;

#[test]
fn first_window_warms_the_font_used_by_its_page() {
    use treen::gpui::PlatformTextSystem as _;

    for (page, tabular) in [
        (Some(Component::Table), false),
        (Some(Component::Tabs), false),
        (Some(Component::NumberInput), true),
        (None, true),
    ] {
        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        app.update(|cx| {
            theme::apply(r#"{"tokens":{"font":{"family":"Custom","body_weight":500}}}"#, cx).unwrap();
            crate::prewarm_first_window(page, cx);
        });
        app.run_until_parked();
        app.update(|cx| {
            let mut expected = gpui::font("Custom");
            expected.weight = gpui::FontWeight::MEDIUM;
            if tabular {
                expected.features = gpui::FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
            }
            let id = NoopTextSystem::new().font_id(&expected).unwrap();
            assert_eq!(cx.text_system().get_font_for_id(id), Some(expected), "{page:?}");
        });
    }
}

#[test]
fn only_the_typography_page_prepares_a_distinct_code_font() {
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    app.update(|cx| {
        theme::apply(
            r#"{"tokens":{"font":{"family":"Body","mono":"Code","body_weight":500,"features":{"liga":0}}}}"#,
            cx,
        )
        .unwrap();
        let (body, code) = crate::page_fonts(Component::Typography, cx);
        assert_eq!(body.family.as_ref(), "Body");
        assert_eq!(body.weight, gpui::FontWeight::MEDIUM);
        assert_eq!(
            code,
            Some(gpui::Font {
                family: "Code".into(),
                ..body
            })
        );
        assert!(crate::page_fonts(Component::Button, cx).1.is_none());

        theme::apply(r#"{"tokens":{"font":{"family":"Same","mono":"Same"}}}"#, cx).unwrap();
        assert!(crate::page_fonts(Component::Typography, cx).1.is_none());
    });
}

#[test]
fn only_the_optional_chart_example_uses_stripes_in_both_themes() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Chart), w, cx));
        let variants = Component::Chart.variants();
        let optional = variants
            .iter()
            .position(|v| v.title == "examples.chart_stripes")
            .unwrap();
        for variant in variants.iter().chain([Component::Chart.usage()]) {
            let code = (variant.code)(&view.read(cx).examples);
            assert_eq!(
                [
                    "Chart::new(",
                    "Chart::new_visible(",
                    "Chart::auto(",
                    "SegmentedBar::new(",
                    "SegmentedBar::auto("
                ]
                .iter()
                .map(|pattern| code.matches(pattern).count())
                .sum::<usize>(),
                code.matches(".accessibility_label(").count(),
                "every chart in {} should have an accessible name",
                variant.title
            );
            if variant.title == "examples.chart_stripes" {
                assert_eq!(code.matches("ChartFill::striped(").count(), 1);
                assert_eq!(code.matches(".series(").count(), 5);
                assert_eq!(code.matches(".series_with_fill(").count(), 1);
            } else {
                assert!(!code.contains("striped("), "unexpected stripes in {}", variant.title);
                assert!(!code.contains("chart-stripe"));
            }
        }
        for mode in [theme::ThemeAppearance::Light, theme::ThemeAppearance::Dark] {
            super::super::apply_gallery_theme(mode, cx);
            redraw(w, cx);
            preview(&view, 0, w, cx);
            let ink = cx.theme().color("chart-stripe").unwrap();
            let stripe = gpui::pattern_slash(ink, 2., 4.);
            assert!(!w.painted_quads().iter().any(|q| q.background == stripe));

            preview(&view, optional, w, cx);
            let t = cx.theme();
            let preset = theme::ThemeConfig::for_mode(mode).resolve().unwrap();
            let marks = w.painted_quads();
            for key in ["chart-1", "chart-2", "chart-3", "chart-4", "chart-5"] {
                let color = preset.color(key).unwrap();
                assert_eq!(t.color(key), Some(color));
                assert_ne!(ink, color);
                assert!(marks.iter().any(|q| q.background.as_solid() == Some(color)));
            }
            assert!(marks.iter().any(|q| q.background == stripe));
        }
    })
    .unwrap();
}

#[test]
fn chart_reference_expands_below_the_preview_and_copy_keeps_the_example() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Chart), w, cx));
        redraw(w, cx);
        let scroll = view.read(cx).detail.clone();
        let first = scroll.bounds_for_item(1).unwrap();
        let toggle = point(first.center().x, first.bottom() - cx.theme().controls().md.height / 2.);
        click(toggle, w, cx);
        redraw(w, cx);
        assert!(scroll.bounds_for_item(1).unwrap().size.height > first.size.height);
        let copy = point(
            first.right() - px(12.),
            first.top() + cx.theme().controls().sm.height / 2.,
        );
        click(copy, w, cx);
        let code = cx.read_from_clipboard().unwrap().text().unwrap();
        assert_eq!(code, (Component::Chart.variants()[0].code)(&view.read(cx).examples));
        assert_eq!(code.matches(".series(").count(), 1);
        let grouped = Component::Chart
            .variants()
            .iter()
            .find(|v| v.title == "examples.chart_grouped")
            .unwrap();
        assert_eq!((grouped.code)(&view.read(cx).examples).matches(".series(").count(), 2);
        assert!(!code.contains("ChartFill"));
        click(toggle, w, cx);
        redraw(w, cx);
        assert_eq!(scroll.bounds_for_item(1).unwrap().size.height, first.size.height);
    })
    .unwrap();
}

#[test]
fn pressable_avatar_opens_a_notification_on_click_and_keyboard_activation() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Avatar), w, cx));
        redraw(w, cx);
        let variants = Component::Avatar.variants();
        let index = variants
            .iter()
            .position(|v| v.title == "examples.pressable_avatar")
            .unwrap();
        let center = preview(&view, index, w, cx);
        assert!(treen::notification_list(w, cx).is_none());
        click(center, w, cx);
        redraw(w, cx);
        assert!(treen::notification_list(w, cx).is_some());
        treen::clear_overlays(w, cx);
        redraw(w, cx);
        assert!(treen::notification_list(w, cx).is_none());
        press("enter", w, cx);
        assert!(treen::notification_list(w, cx).is_some());
    })
    .unwrap();
}

#[test]
fn status_buttons_show_all_three_treatments_in_both_themes() {
    use theme::{ActiveTheme as _, ThemeAppearance, ThemeConfig};

    let (mut app, handle, view) = gallery(size(px(880.), px(600.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Button), w, cx));
        let variants = Component::Button.variants();
        for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
            ThemeConfig::for_mode(mode).resolve().unwrap().install(cx);
            redraw(w, cx);
            let t = cx.theme();
            for (title, method, soft, solid) in [
                (
                    "examples.success",
                    ".success()",
                    t.status(StatusColor::Success).soft,
                    t.success,
                ),
                (
                    "examples.warning",
                    ".warning()",
                    t.status(StatusColor::Warning).soft,
                    t.warning,
                ),
                (
                    "examples.destructive",
                    ".destructive()",
                    t.status(StatusColor::Destructive).soft,
                    t.destructive,
                ),
            ] {
                let index = variants.iter().position(|v| v.title == title).unwrap();
                let center = preview(&view, index, w, cx);
                let code = (variants[index].code)(&view.read(cx).examples);
                for part in [method, ".filled(", ".outline()"] {
                    assert!(code.contains(part), "{title} missing {part} in {code}");
                }
                // GPUI may paint a fill and its border in separate passes.
                let quads = w.painted_quads();
                let row = quads.iter().filter(|quad| {
                    let bounds = quad.bounds.map(|p| px(p.as_f32() / w.scale_factor()));
                    bounds.size.height == cx.theme().controls().md.height
                        && (bounds.center().y - center.y).abs() <= px(1.)
                });
                for fill in [soft, solid] {
                    assert!(
                        row.clone().any(|q| q.background.as_solid() == Some(fill)),
                        "{title} in {mode:?}"
                    );
                }
                assert!(
                    row.clone().any(|q| q.border_color == solid.opacity(0.4)),
                    "{title} outline in {mode:?}"
                );
            }
        }
    })
    .unwrap();
}

#[test]
fn review_buttons_update_the_status_and_code_without_affecting_the_other_examples() {
    use crate::pages::button::Review;
    use theme::{ActiveTheme as _, ThemeAppearance, ThemeConfig};

    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Button), w, cx));
        let code = Component::Button.variants().last().unwrap().code;
        for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
            ThemeConfig::for_mode(mode).resolve().unwrap().install(cx);
            redraw(w, cx);
            preview(&view, Component::Button.variants().len() - 1, w, cx);
            let t = cx.theme();
            for (fill, status, method) in [
                (t.status(StatusColor::Success).soft, Review::Approved, ".success()"),
                (
                    t.status(StatusColor::Warning).soft,
                    Review::ChangesRequested,
                    ".warning()",
                ),
            ] {
                click(button_bounds(fill, w, cx).center(), w, cx);
                redraw(w, cx);
                let examples = &view.read(cx).examples;
                assert_eq!(examples.buttons.review, status);
                assert_eq!(examples.buttons.variant, 0);
                assert!(code(examples).contains(method));
                assert!(w.painted_quads().iter().any(|quad| {
                    quad.background.as_solid() == Some(fill)
                        && px(quad.bounds.size.height.as_f32() / w.scale_factor()) < cx.theme().controls().md.height
                }));
            }
            // The pointer is still over the warning action.
            let warning = button_bounds(cx.theme().status(StatusColor::Warning).soft_hover, w, cx);
            let reset = warning.right() + cx.theme().space().s8 + cx.theme().controls().sm.height / 2.;
            click(point(reset, warning.center().y), w, cx);
            assert_eq!(view.read(cx).examples.buttons.review, Review::Pending);
        }
    })
    .unwrap();
}

#[test]
fn status_badges_follow_the_installed_theme() {
    use theme::{ActiveTheme as _, ThemeAppearance, ThemeConfig};

    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Badge), w, cx));
        for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
            let mut config = ThemeConfig::for_mode(mode);
            config.colors.success = config.colors.primary;
            config.resolve().unwrap().install(cx);
            redraw(w, cx);
            let t = cx.theme();
            let colors = [
                t.status(StatusColor::Success).soft,
                t.status(StatusColor::Destructive).soft,
                t.status(StatusColor::Warning).soft,
                t.status(StatusColor::Info).soft,
            ];
            let status = Component::Badge
                .variants()
                .iter()
                .position(|v| v.title == "examples.with_status")
                .unwrap();
            preview(&view, status, w, cx);
            let quads = w.painted_quads();
            for tint in colors {
                assert!(
                    quads.iter().any(|q| q.background.as_solid() == Some(tint)),
                    "{mode:?} badge missing theme tint {tint:?}"
                );
            }
        }
    })
    .unwrap();
}

#[test]
fn notification_position_buttons_show_the_corresponding_code_and_stack() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Notification), w, cx));
        redraw(w, cx);
        let variants = Component::Notification.variants();
        let index = variants.iter().position(|v| v.title == "examples.positions").unwrap();
        let center = preview(&view, index, w, cx);
        let x = px(120.) + cx.theme().space().s8;
        let y = cx.theme().controls().sm.height + cx.theme().space().s8;
        for (column, row, name) in [
            (-1., -1., "TopLeft"),
            (0., -1., "TopCenter"),
            (1., -1., "TopRight"),
            (0., 0., "Center"),
            (-1., 1., "BottomLeft"),
            (0., 1., "BottomCenter"),
            (1., 1., "BottomRight"),
        ] {
            click(center + point(x * column, y * row), w, cx);
            redraw(w, cx);
            let code = (variants[index].code)(&view.read(cx).examples);
            assert!(code.contains(&format!("NotificationPosition::{name}")), "{code}");
            assert!(treen::notification_list(w, cx).is_some());
            treen::clear_overlays(w, cx);
            redraw(w, cx);
        }
    })
    .unwrap();
}

#[test]
fn stepper_size_tabs_update_the_markers_and_the_copyable_code_together() {
    let (mut app, handle, view) = gallery(size(px(880.), px(600.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Stepper), w, cx));
        redraw(w, cx);
        let variants = Component::Stepper.variants();
        let index = variants.iter().position(|v| v.title == "examples.sizes").unwrap();
        let center = preview(&view, index, w, cx);
        let tabs = w
            .painted_quads()
            .into_iter()
            .filter(|q| q.background.as_solid() == Some(cx.theme().muted))
            .map(|q| q.bounds.map(|p| px(p.as_f32() / w.scale_factor())))
            .find(|b| b.size.height == cx.theme().controls().sm.height && b.center().x == center.x)
            .expect("size selector");
        for (i, (code, side)) in [
            ("XSmall", 20.),
            ("Small", 24.),
            ("Medium", 44.),
            ("Large", 52.),
            ("px(36.)", 36.),
        ]
        .into_iter()
        .enumerate()
        {
            let x = tabs.left() + tabs.size.width * ((i as f32 + 0.5) / 5.);
            click(point(x, tabs.center().y), w, cx);
            redraw(w, cx);
            assert!((variants[index].code)(&view.read(cx).examples).contains(code));
            assert!(
                w.painted_quads().iter().any(|q| {
                    let marker = q.bounds.map(|p| px(p.as_f32() / w.scale_factor()));
                    q.background.as_solid() == Some(cx.theme().primary)
                        && marker.top() > tabs.bottom()
                        && marker.size == size(px(side), px(side))
                }),
                "{code}"
            );
        }
    })
    .unwrap();
}

#[test]
fn checkbox_and_switch_previews_keep_independent_state_and_ignore_disabled_clicks() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    for page in [Component::Checkbox, Component::Switch] {
        app.update_window(handle, |_, w, cx| {
            view.update(cx, |gallery, cx| gallery.open(Some(page), w, cx));
            redraw(w, cx);
            if page == Component::Checkbox {
                click(preview(&view, 2, w, cx), w, cx);
                redraw(w, cx);
                let all = [Some(false), Some(true), Some(true), Some(false), Some(false)];
                assert_eq!(view.read(cx).examples.checks, all);
                click(preview(&view, 3, w, cx), w, cx);
                assert_eq!(view.read(cx).examples.checks, all);
                click(preview(&view, 0, w, cx), w, cx);
                redraw(w, cx);
                assert_eq!(view.read(cx).examples.checks[0], Some(true));
                press("space", w, cx);
                assert_eq!(view.read(cx).examples.checks, all);
                click(preview(&view, 4, w, cx), w, cx);
                assert_eq!(view.read(cx).examples.checks[4], Some(true));
                assert_eq!(view.read(cx).examples.checks[0], Some(false));
            } else {
                click(preview(&view, 0, w, cx), w, cx);
                redraw(w, cx);
                assert_eq!(view.read(cx).examples.switches, [false, false, true, true, true]);
                click(preview(&view, 2, w, cx), w, cx);
                assert_eq!(view.read(cx).examples.switches, [false, false, true, true, true]);
                let track = preview(&view, 4, w, cx) + point(px(336. / 2. - 16.), px(0.));
                click(track, w, cx);
                assert_eq!(view.read(cx).examples.switches, [false, false, true, true, false]);
            }
        })
        .unwrap();
    }
}

#[test]
fn switch_transition_shares_one_phase_and_reverses_in_place() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    let (at, duration, row) = app
        .update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(false);
            view.update(cx, |gallery, cx| gallery.open(Some(Component::Switch), w, cx));
            redraw(w, cx);
            let index = Component::Switch.variants().iter().position(|v| v.standalone).unwrap();
            let center = preview(&view, index, w, cx);
            let row = cx.theme().controls().md.height;
            let at = center - point(px(0.), (row + cx.theme().space().s8) / 2.);
            (at, cx.theme().motion_tokens().duration_enter, row)
        })
        .unwrap();
    let mut sample = |elapsed, toggle, reduced| {
        app.advance_clock(elapsed);
        app.update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(reduced);
            if toggle {
                click(at, w, cx);
            }
            redraw(w, cx);
            let quads = w.painted_quads();
            let height = quads
                .iter()
                .find(|q| q.background.as_solid() == Some(cx.theme().status(StatusColor::Success).soft))
                .map_or(0., |q| q.bounds.size.height.as_f32() / w.scale_factor());
            let opacity = quads
                .iter()
                .filter(|q| q.bounds.size.width.as_f32() == 6. * w.scale_factor())
                .filter_map(|q| q.background.as_solid())
                .find(|color| *color == cx.theme().success.opacity(color.a))
                .map_or(0., |color| color.a);
            (height, opacity)
        })
        .unwrap()
    };
    let now = std::time::Duration::ZERO;
    assert_eq!(sample(now, true, false), (0., 0.));
    let early = sample(duration / 4, false, false);
    assert!(early.0 > 0. && early.1 == 0., "{early:?}");
    let middle = sample(duration / 4, false, false);
    assert!((middle.0 - row.as_f32() * 2. / 3.).abs() <= 1., "{middle:?}");
    assert!((middle.1 - 1. / 3.).abs() < 0.01, "{middle:?}");
    assert_eq!(sample(now, true, false), middle);
    assert_eq!(sample(duration, false, false), (0., 0.));
    assert_eq!(sample(now, true, true), (row.as_f32(), 1.));
}

#[test]
fn tabs_move_focus_before_activation_and_skip_disabled_items() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Tabs), w, cx));
        redraw(w, cx);
        click(preview(&view, 0, w, cx), w, cx);
        redraw(w, cx);
        press("home", w, cx);
        press("space", w, cx);
        press("right", w, cx);
        assert_eq!(view.read(cx).examples.tabs, [0, 1, 1, 0]);
        press("enter", w, cx);
        assert_eq!(view.read(cx).examples.tabs, [1, 1, 1, 0]);
        press("end", w, cx);
        press("space", w, cx);
        assert_eq!(view.read(cx).examples.tabs, [2, 1, 1, 0]);
        click(preview(&view, 2, w, cx), w, cx);
        redraw(w, cx);
        press("end", w, cx);
        press("right", w, cx);
        press("enter", w, cx);
        assert_eq!(view.read(cx).examples.tabs, [2, 1, 0, 0]);
    })
    .unwrap();
}

#[test]
fn icon_search_resets_the_selection_and_does_not_filter_components() {
    use treen::IconName;

    let (mut app, handle, view) = gallery(size(px(880.), px(600.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Icon), w, cx));
        redraw(w, cx);
    })
    .unwrap();
    for (query, selected) in [
        ("coffee", Some(IconName::Coffee)),
        ("missing-icon-xyz", None),
        ("", IconName::ALL.first().copied()),
    ] {
        app.update_window(handle, |_, w, cx| {
            let search = view.read(cx).examples.icons.get().unwrap().query.clone();
            search.update(cx, |input, cx| input.replace_all(query, w, cx));
        })
        .unwrap();
        app.update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let gallery = view.read(cx);
            assert_eq!(gallery.examples.icons.get().unwrap().selected(), selected);
            assert_eq!(gallery.page, Some(Component::Icon));
            assert_eq!(gallery.filtered, Component::ALL);
        })
        .unwrap();
    }
}
