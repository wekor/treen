use super::{Tab, TabBar, TabVariant};
use crate::Sizable as _;
use gpui::{Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

const VARIANTS: [TabVariant; 6] = [
    TabVariant::Segmented,
    TabVariant::Underline,
    TabVariant::Pill,
    TabVariant::Outline,
    TabVariant::Plain,
    TabVariant::Folder,
];

#[test]
fn text_and_configured_tabs_share_selection_focus_and_accessible_names() {
    use crate::tests::{accessibility_nodes, press};

    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            TabBar::new("settings")
                .children(["General", "Access"])
                .child(Tab::new().label("Disabled").disabled(true))
                .child(String::from("Files"))
                .child(gpui::SharedString::from("Help"))
                .panel(|index, _, _| ["General", "Access", "Disabled", "Files", "Help"][index])
        }
    }

    let mut app = crate::tests::themed_app();
    let (_, cx) = app.add_window_view(|_, _| Host);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    for name in ["Access", "Files", "Help", "General"] {
        press(cx, "right");
        press(cx, "enter");
        cx.update(|w, _| {
            let tree = accessibility_nodes(w);
            assert!(tree.values().any(|node| {
                let aria = &node["aria"];
                aria["role"] == "Tab" && aria["label"] == name && aria["selected"] == true
            }));
            assert!(
                tree.values()
                    .any(|node| node["aria"]["role"] == "TabPanel" && node["aria"]["label"] == name)
            );
        });
    }
}

#[test]
fn counts_leave_room_for_toolbar_controls_in_every_variant() {
    struct Toolbar {
        variant: TabVariant,
        counts: Option<[usize; 4]>,
        selected: usize,
    }
    impl Render for Toolbar {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let labels = ["全部", "审核中", "合作中", "已终止"];
            let tabs = TabBar::new("providers")
                .with_variant(self.variant)
                .selected_index(self.selected)
                .underline()
                .children(
                    labels
                        .into_iter()
                        .enumerate()
                        .map(|(i, label)| Tab::new().label(label).count(self.counts.map(|counts| counts[i]))),
                );
            div()
                .w(px(960.))
                .h(px(32.))
                .flex()
                .flex_wrap()
                .gap(px(12.))
                .items_center()
                .child(tabs)
                .child(
                    div()
                        .ml_auto()
                        .flex()
                        .gap(px(12.))
                        .debug_selector(|| "filters".into())
                        .child(div().w(px(160.)).h(px(32.)))
                        .child(div().w(px(210.)).h(px(32.))),
                )
        }
    }

    let mut app = crate::tests::themed_app();
    let (view, cx) = app.add_window_view(|_, _| Toolbar {
        variant: TabVariant::default(),
        counts: None,
        selected: 0,
    });
    for variant in VARIANTS {
        for counts in [None, Some([107, 783, 95, 12])] {
            let mut initial = None;
            for selected in 0..4 {
                let runs = cx.update(|w, cx| {
                    view.update(cx, |toolbar, cx| {
                        *toolbar = Toolbar {
                            variant,
                            counts,
                            selected,
                        };
                        cx.notify();
                    });
                    w.draw(cx).clear(cx);
                    w.painted_underlines().iter().map(|run| run.bounds).collect::<Vec<_>>()
                });
                let filters = cx.debug_bounds("filters").unwrap();
                assert_eq!(filters.top(), px(0.), "{variant:?} {counts:?}");
                assert_eq!(filters.right(), px(960.));
                assert_eq!(runs.len(), if counts.is_some() { 8 } else { 4 });
                assert_eq!(initial.get_or_insert_with(|| runs.clone()), &runs, "{variant:?}");
            }
        }
    }
}

#[test]
fn overflowing_tabs_reveal_keyboard_focus_before_activation() {
    use crate::{ActiveTheme as _, LayoutDirection, tests::press};

    struct Bar {
        variant: TabVariant,
        selected: usize,
    }
    impl Render for Bar {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().flex().w(px(150.)).child(
                TabBar::new("narrow")
                    .with_variant(self.variant)
                    .selected_index(self.selected)
                    .children(["first", "middle", "last"].map(|name| {
                        Tab::new()
                            .id(name)
                            .label(name)
                            .count(107)
                            .child(div().size(px(8.)).debug_selector(|| name.into()))
                    }))
                    .on_select(cx.listener(|bar, &ix, _, cx| {
                        bar.selected = ix;
                        cx.notify();
                    })),
            )
        }
    }
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for variant in VARIANTS {
            let mut app = crate::tests::themed_app();
            app.update(|cx| {
                direction.set_global(cx);
                cx.set_reduce_motion(true);
            });
            let (view, cx) = app.add_window_view(|_, _| Bar { variant, selected: 0 });
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                w.focus_next(cx);
            });
            for (key, name, previous, next) in [("end", "last", 0, 2), ("home", "first", 2, 0)] {
                press(cx, key);
                cx.update(|w, cx| {
                    w.draw(cx).clear(cx);
                    assert_eq!(view.read(cx).selected, previous);
                });
                let mark = cx.debug_bounds(name).unwrap();
                assert!(
                    mark.left() >= px(0.) && mark.right() <= px(150.),
                    "{direction:?} {variant:?} {name} {mark:?}"
                );
                press(cx, "enter");
                cx.update(|w, cx| {
                    assert_eq!(view.read(cx).selected, next);
                    w.draw(cx).clear(cx);
                    let color = match variant {
                        TabVariant::Segmented => cx.theme().background,
                        TabVariant::Underline => cx.theme().primary,
                        _ => return,
                    };
                    let x = mark.center().x.as_f32() * w.scale_factor();
                    assert!(
                        w.painted_quads().iter().any(|quad| {
                            quad.background.as_solid() == Some(color)
                                && quad.bounds.left().as_f32() <= x
                                && quad.bounds.right().as_f32() >= x
                        }),
                        "{direction:?} {variant:?} {name} selection should cover the marker at {x}"
                    );
                });
            }
        }
    }
}

#[test]
fn selection_and_change_handlers_are_replaced_while_button_listeners_append() {
    use crate::{
        Button, Checkbox, Switch,
        tests::{press, themed_app},
    };
    use gpui::*;
    #[derive(Default)]
    struct Host(Vec<&'static str>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(280.))
                .flex()
                .flex_col()
                .child(
                    TabBar::new("bar")
                        .selected_index(0)
                        .child(Tab::new().label("One"))
                        .on_select(|_, _, _| panic!("replaced tab handler ran"))
                        .on_select(cx.listener(|host, &ix, _, _| {
                            assert_eq!(ix, 0);
                            host.0.push("reselect");
                        })),
                )
                .child(
                    Checkbox::new("check")
                        .label("Check")
                        .on_change(|_, _, _| panic!("replaced checkbox handler ran"))
                        .on_change(cx.listener(|host, &next: &bool, _, _| {
                            assert!(next);
                            host.0.push("check");
                        })),
                )
                .child(
                    Switch::new("toggle")
                        .checked(true)
                        .on_change(|_, _, _| panic!("replaced switch handler ran"))
                        .on_change(cx.listener(|host, &next: &bool, _, _| {
                            assert!(!next);
                            host.0.push("switch");
                        })),
                )
                .child(
                    Button::new("button")
                        .label("Button")
                        .on_click(cx.listener(|host, _, _, _| host.0.push("first")))
                        .on_click(cx.listener(|host, _, _, _| host.0.push("second"))),
                )
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Host::default());
    cx.update(|w, cx| w.draw(cx).clear(cx));
    for _ in 0..4 {
        cx.update(|w, cx| {
            w.focus_next(cx);
            w.draw(cx).clear(cx);
        });
        press(cx, "space");
    }
    cx.update(|_, cx| assert_eq!(view.read(cx).0, ["reselect", "check", "switch", "first", "second"]));
}

#[test]
fn keyed_tabs_keep_focus_when_moved_and_fall_back_when_removed_or_disabled() {
    struct Host {
        keys: Vec<&'static str>,
        disabled: Option<&'static str>,
        picks: Vec<&'static str>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            TabBar::new("tabs")
                .selected_id("a")
                .children(self.keys.iter().map(|&key| {
                    Tab::new()
                        .id(key)
                        .label("Same label")
                        .disabled(self.disabled == Some(key))
                }))
                .on_select(cx.listener(|host, &i, _, _| host.picks.push(host.keys[i])))
        }
    }
    let mut app = crate::tests::themed_app();
    let (view, cx) = app.add_window_view(|_, _| Host {
        keys: vec!["a", "b"],
        disabled: None,
        picks: Vec::new(),
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    crate::tests::press(cx, "right");
    for (keys, disabled, expected) in [
        (vec!["x", "a", "b"], None, "b"),
        (vec!["b", "x", "a"], None, "b"),
        (vec!["x", "a"], None, "a"),
        (vec!["x", "a"], Some("a"), "x"),
    ] {
        cx.update(|w, cx| {
            view.update(cx, |host, cx| {
                host.keys = keys;
                host.disabled = disabled;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        crate::tests::press(cx, "enter");
        cx.update(|_, cx| {
            view.update(cx, |host, _| {
                assert_eq!(host.picks, [expected]);
                host.picks.clear();
            })
        });
    }
}

#[test]
fn horizontal_keys_follow_visual_order_but_home_end_and_picks_use_logical_indices() {
    use crate::{
        LayoutDirection,
        tests::{press, themed_app},
    };
    struct Bar(Vec<usize>);
    impl Render for Bar {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            TabBar::new("bar")
                .selected_index(0)
                .children(["first", "skip", "middle", "last"].map(|name| {
                    Tab::new()
                        .id(name)
                        .disabled(name == "skip")
                        .child(div().w(px(32.)).h(px(12.)).debug_selector(|| name.into()))
                }))
                .on_select(cx.listener(|bar, &ix, _, _| bar.0.push(ix)))
        }
    }
    let mut app = themed_app();
    let (bar, cx) = app.add_window_view(|_, _| Bar(Vec::new()));
    for (direction, next, previous) in [
        (LayoutDirection::Rtl, "left", "right"),
        (LayoutDirection::Ltr, "right", "left"),
    ] {
        cx.update(|w, cx| {
            direction.set_global(cx);
            w.draw(cx).clear(cx);
            if w.focused(cx).is_none() {
                w.focus_next(cx);
            }
        });
        let first = cx.debug_bounds("first").unwrap().left();
        let last = cx.debug_bounds("last").unwrap().left();
        assert_eq!(first > last, direction.is_rtl());
        for key in ["home", next, "enter", previous, "enter", "end", "enter", next, "enter"] {
            press(cx, key);
        }
        cx.update(|_, cx| bar.update(cx, |bar, _| assert_eq!(std::mem::take(&mut bar.0), [2, 0, 3, 0])));
    }
}

#[test]
fn indicator_tracks_width_order_and_direction_in_the_same_frame() {
    use crate::{ActiveTheme as _, LayoutDirection};
    struct Bar {
        width: f32,
        order: [&'static str; 2],
    }
    impl Render for Bar {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(
                TabBar::new("tabs")
                    .w(px(self.width))
                    .selected_id("b")
                    .children(self.order.map(|id| {
                        Tab::new()
                            .id(id)
                            .child(div().size(px(12.)).debug_selector(|| id.into()))
                    })),
            )
        }
    }
    let mut app = crate::tests::themed_app();
    app.update(|cx| cx.set_reduce_motion(true));
    let (view, cx) = app.add_window_view(|_, _| Bar {
        width: 192.,
        order: ["a", "b"],
    });
    for (width, order, direction) in [
        (192., ["a", "b"], LayoutDirection::Ltr),
        (240., ["a", "b"], LayoutDirection::Ltr),
        (240., ["a", "b"], LayoutDirection::Rtl),
        (184., ["b", "a"], LayoutDirection::Rtl),
        (184., ["a", "c"], LayoutDirection::Ltr),
    ] {
        let indicator = cx.update(|w, cx| {
            direction.set_global(cx);
            view.update(cx, |bar, cx| {
                *bar = Bar { width, order };
                cx.notify();
            });
            w.draw(cx).clear(cx);
            w.painted_quads()
                .iter()
                .find(|q| q.background.as_solid() == Some(cx.theme().background))
                .map(|q| {
                    (
                        q.bounds.center().x.as_f32() / w.scale_factor(),
                        q.bounds.size.width.as_f32() / w.scale_factor(),
                    )
                })
        });
        if let Some(tab) = cx.debug_bounds("b") {
            let (center, span) = indicator.expect("selection background");
            assert!((center - tab.center().x.as_f32()).abs() <= 1.);
            assert_eq!(span, width * 0.5 - 5.);
        } else {
            assert!(indicator.is_none());
        }
    }
}

#[test]
fn selection_animates_then_stops_and_reduced_motion_snaps() {
    use crate::ActiveTheme as _;
    use std::time::Duration;
    struct Bar(usize);
    impl Render for Bar {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(
                TabBar::new("tabs")
                    .w(px(200.))
                    .selected_index(self.0)
                    .children(["a", "b"].map(|id| Tab::new().id(id).label(id))),
            )
        }
    }
    let mut app = crate::tests::themed_app();
    let (view, cx) = app.add_window_view(|_, _| Bar(0));
    let mut sample = |index, elapsed, reduced| {
        cx.executor().advance_clock(Duration::from_millis(elapsed));
        cx.update(|w, cx| {
            w.simulate_next_frame(cx);
            cx.set_reduce_motion(reduced);
            view.update(cx, |bar, cx| {
                bar.0 = index;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            let x = w
                .painted_quads()
                .iter()
                .find(|q| q.background.as_solid() == Some(cx.theme().background))
                .expect("selection background")
                .bounds
                .origin
                .x
                .as_f32()
                / w.scale_factor();
            (x, w.simulate_next_frame(cx))
        })
    };
    let (first, _) = sample(0, 0, false);
    let (start, pending) = sample(1, 0, false);
    assert_eq!(start, first);
    assert!(pending > 0);
    let (middle, _) = sample(1, 50, false);
    let (end, pending) = sample(1, 2000, false);
    assert!(first < middle && middle < end);
    assert_eq!(pending, 0);
    assert_eq!(sample(0, 0, true), (first, 0));
}

#[test]
fn tab_padding_follows_the_installed_spacing_scale() {
    struct Bars;

    impl Render for Bars {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let bar = |name: &'static str| {
                let fill = div().debug_selector(|| name.into()).size_full();
                TabBar::new(name).child(Tab::new().child(fill))
            };
            div().flex().flex_col().child(bar("small").small()).child(bar("medium"))
        }
    }

    let mut app = crate::tests::themed_app();
    let (_, cx) = app.add_window_view(|_, _| Bars);
    for (s2, s6, small, medium) in [(2., 6., 22., 24.), (4., 6., 18., 24.), (2., 8., 22., 22.)] {
        cx.update(|window, cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.spacing.s2 = px(s2);
            config.tokens.spacing.s6 = px(s6);
            config.resolve().unwrap().install(cx);
            window.refresh();
            window.draw(cx).clear(cx);
        });
        assert_eq!(cx.debug_bounds("small").unwrap().size.height, px(small));
        assert_eq!(cx.debug_bounds("medium").unwrap().size.height, px(medium));
    }
}

#[test]
fn narrow_full_width_tabs_keep_counts_and_selection_inside_the_bar() {
    use crate::{ActiveTheme as _, LayoutDirection};

    struct Bar {
        width: f32,
        count: Option<usize>,
    }
    impl Render for Bar {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().w(px(self.width)).child(
                TabBar::new("tabs")
                    .w_full()
                    .underline()
                    .selected_index(2)
                    .child(Tab::new().label("All").count(128))
                    .child(Tab::new().label("Pending").count(self.count))
                    .child(Tab::new().label("Done")),
            )
        }
    }

    let mut app = crate::tests::themed_app();
    app.update(|cx| cx.set_reduce_motion(true));
    let (view, cx) = app.add_window_view(|_, _| Bar {
        width: 180.,
        count: None,
    });
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for (width, count) in [(180., None), (180., Some(12)), (220., Some(123456))] {
            cx.update(|w, cx| {
                direction.set_global(cx);
                view.update(cx, |bar, cx| {
                    *bar = Bar { width, count };
                    cx.notify();
                });
                w.draw(cx).clear(cx);
                let quads = w.painted_quads();
                let bounds = |color| {
                    quads
                        .iter()
                        .find(|q| q.background.as_solid() == Some(color))
                        .unwrap()
                        .bounds
                };
                let bar = bounds(cx.theme().muted);
                let selected = bounds(cx.theme().background);
                assert!(bar.size.width.as_f32() <= width * w.scale_factor());
                assert!(selected.is_contained_within(&bar));
                let lines = w.painted_underlines();
                let counts = lines.iter().filter(|line| line.color == cx.theme().muted_foreground);
                assert_eq!(counts.clone().count(), 1 + usize::from(count.is_some()));
                for line in counts {
                    assert!(line.bounds.is_contained_within(&bar));
                    assert!(line.bounds.is_contained_within(&line.content_mask.bounds));
                }
            });
        }
    }
}

#[test]
fn narrow_tabs_preserve_reading_order_and_announce_the_full_count() {
    use crate::{ActiveTheme as _, LayoutDirection, tests::accessibility_nodes};

    struct Bar(f32);
    impl Render for Bar {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(
                TabBar::new("tabs")
                    .w(px(self.0))
                    .underline()
                    .selected_index(0)
                    .child(Tab::new().label("Pending invitations").count(123456)),
            )
        }
    }

    let mut app = crate::tests::themed_app();
    let (view, cx) = app.add_window_view(|_, _| Bar(400.));
    cx.simulate_accessibility_activation();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let mut measure = |width| {
            cx.update(|w, cx| {
                direction.set_global(cx);
                view.update(cx, |bar, cx| {
                    bar.0 = width;
                    cx.notify();
                });
                w.draw(cx).clear(cx);
                assert!(accessibility_nodes(w).values().any(|node| {
                    node["aria"]["role"] == "Tab" && node["aria"]["label"] == "Pending invitations, 123456"
                }));
                // Underlines expose the positions of the two text runs without test-only elements.
                let lines = w.painted_underlines();
                let bounds = |color| lines.iter().find(|line| line.color == color).unwrap().bounds;
                let label = bounds(cx.theme().foreground);
                let count = bounds(cx.theme().muted_foreground);
                let (left, right) = if direction.is_rtl() {
                    (count, label)
                } else {
                    (label, count)
                };
                let gap = (right.left().as_f32() - left.right().as_f32()) / w.scale_factor();
                assert!(left.left().as_f32() >= 0.);
                assert!(right.right().as_f32() <= width * w.scale_factor());
                let expected_gap = cx.theme().space().s4.as_f32();
                assert!(gap >= expected_gap - 1., "width {width}, gap {gap}");
                if width == 400. {
                    assert!((gap - expected_gap).abs() <= 1.);
                }
                (label.size.width, count.size.width)
            })
        };
        let (wide_label, wide_count) = measure(400.);
        for width in [84., 108., 112.] {
            let (narrow_label, narrow_count) = measure(width);
            assert!(narrow_label < wide_label);
            assert!(narrow_count.as_f32() > 0.);
            if width >= 108. {
                assert_eq!(narrow_count, wide_count);
            } else {
                assert!(narrow_count < wide_count);
            }
        }
    }
}

#[test]
fn full_width_tabs_center_changing_counts_without_moving_other_tabs() {
    use crate::{ActiveTheme as _, LayoutDirection, tests::accessibility_nodes};

    struct Bar(Option<usize>);
    impl Render for Bar {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().w(px(330.)).child(
                TabBar::new("inbox")
                    .w_full()
                    .underline()
                    .selected_index(0)
                    .child(Tab::new().label("New").count(self.0))
                    .child(
                        Tab::new()
                            .label("Read")
                            .count(self.0)
                            .child(div().size(px(8.)).debug_selector(|| "mark".into())),
                    )
                    .child(Tab::new().label("Archive")),
            )
        }
    }

    let mut app = crate::tests::themed_app();
    app.update(|cx| cx.set_reduce_motion(true));
    let (view, cx) = app.add_window_view(|_, _| Bar(None));
    cx.simulate_accessibility_activation();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let mut measure = |count: Option<usize>| {
            let bounds = cx.update(|window, cx| {
                direction.set_global(cx);
                view.update(cx, |bar, cx| {
                    bar.0 = count;
                    cx.notify();
                });
                window.draw(cx).clear(cx);
                let indicator = window
                    .painted_quads()
                    .iter()
                    .find(|q| q.background.as_solid() == Some(cx.theme().background))
                    .unwrap()
                    .bounds;
                let lines = window.painted_underlines();
                let mut selected: Vec<_> = lines
                    .iter()
                    .filter(|line| line.bounds.is_contained_within(&indicator))
                    .map(|line| line.bounds)
                    .collect();
                selected.sort_by_key(|line| line.left());
                assert_eq!(selected.len(), 1 + usize::from(count.is_some()));
                let first = selected.first().unwrap();
                let last = selected.last().unwrap();
                let center = (first.left().as_f32() + last.right().as_f32()) * 0.5;
                assert!(
                    (center - indicator.center().x.as_f32()).abs() <= window.scale_factor(),
                    "{direction:?} {count:?} {selected:?} {indicator:?}"
                );
                if count.is_some() && count != Some(usize::MAX) {
                    let gap = (last.left().as_f32() - first.right().as_f32()) / window.scale_factor();
                    assert!((gap - cx.theme().space().s4.as_f32()).abs() <= 1.);
                }
                let neighbor = lines
                    .iter()
                    .find(|line| {
                        if direction.is_rtl() {
                            line.bounds.center().x < indicator.left() - indicator.size.width
                        } else {
                            line.bounds.center().x > indicator.right() + indicator.size.width
                        }
                    })
                    .expect("unchanged third tab")
                    .bounds;
                let expected = count.map_or_else(|| "New".to_owned(), |n| format!("New, {n}"));
                assert!(
                    accessibility_nodes(window)
                        .values()
                        .any(|n| n["aria"]["label"] == expected)
                );
                (indicator, neighbor)
            });
            (bounds, cx.debug_bounds("mark").unwrap())
        };
        let reference = measure(None);
        for count in [0, 9, 10, 11, 88, 99, 100, 999, 1000, 111111, 888888, usize::MAX, 9] {
            assert_eq!(measure(Some(count)), reference, "{direction:?}, {count}");
        }
        assert_eq!(measure(None), reference);
    }
}

#[test]
fn clicking_a_count_focuses_its_tab_for_keyboard_navigation() {
    use crate::{
        ActiveTheme as _,
        tests::{accessibility_nodes, press},
    };

    struct Bar(usize, TabVariant);
    impl Render for Bar {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            TabBar::new("inbox")
                .with_variant(self.1)
                .underline()
                .selected_index(self.0)
                .child(Tab::new().label("New").count(1000))
                .child(Tab::new().label("Read"))
                .on_select(cx.listener(|bar, &ix, _, cx| {
                    bar.0 = ix;
                    cx.notify();
                }))
        }
    }

    let mut app = crate::tests::themed_app();
    let (view, cx) = app.add_window_view(|_, _| Bar(1, TabVariant::default()));
    cx.simulate_accessibility_activation();
    for variant in VARIANTS {
        let at = cx.update(|window, cx| {
            view.update(cx, |bar, cx| {
                bar.1 = variant;
                cx.notify();
            });
            window.draw(cx).clear(cx);
            assert!(
                accessibility_nodes(window)
                    .values()
                    .any(|n| { n["aria"]["role"] == "Tab" && n["aria"]["label"] == "New, 1000" })
            );
            let lines = window.painted_underlines();
            let count = lines
                .iter()
                .find(|line| line.color == cx.theme().muted_foreground)
                .unwrap();
            count.bounds.center().map(|v| px(v.as_f32() / window.scale_factor()))
        });
        cx.simulate_click(at, gpui::Modifiers::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).0, 0));
        press(cx, "right");
        press(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).0, 1));
    }
}

#[test]
fn counts_are_announced_with_their_labels_and_preserve_custom_children() {
    use crate::tests::{accessibility_nodes, themed_app};
    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            TabBar::new("tabs")
                .selected_index(0)
                .child(Tab::new().label("All").count(128))
                .child(Tab::new().label("Open").count(0).disabled(true))
                .child(Tab::new().label("Done").count(None))
                .child(Tab::new().count(7))
                .child(Tab::new().label("New\nmessages").count(3))
                .child(
                    Tab::new()
                        .label("Shared")
                        .count(2)
                        .child(div().size(px(8.)).debug_selector(|| "trailing".into())),
                )
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Host);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        for label in ["All, 128", "Open, 0", "Done", "7", "New\nmessages, 3", "Shared, 2"] {
            assert!(
                nodes
                    .values()
                    .any(|n| n["aria"]["role"] == "Tab" && n["aria"]["label"] == label),
                "missing tab label {label:?}"
            );
        }
    });
    assert_eq!(cx.debug_bounds("trailing").unwrap().size.width, px(8.));
}

#[test]
fn passive_layout_changes_preserve_scroll_and_keyboard_navigation_reveals_the_target() {
    use crate::tests::{dispatch_swipe, press};
    struct Bar {
        variant: TabVariant,
        width: f32,
        loaded: bool,
    }
    impl Render for Bar {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().w(px(self.width)).child(
                TabBar::new("bar")
                    .with_variant(self.variant)
                    .selected_index(3)
                    .children(["A", "B", "C"].map(|name| Tab::new().label(name).count(self.loaded.then_some(123456))))
                    .child(
                        Tab::new()
                            .label("D")
                            .child(div().size(px(8.)).debug_selector(|| "selected".into())),
                    ),
            )
        }
    }
    for variant in VARIANTS {
        for loaded in [false, true] {
            let mut app = crate::tests::themed_app();
            let (bar, cx) = app.add_window_view(|_, _| Bar {
                variant,
                width: if loaded { 500. } else { 150. },
                loaded,
            });
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                bar.update(cx, |bar, cx| {
                    bar.width = 150.;
                    bar.loaded = true;
                    cx.notify();
                });
                w.draw(cx).clear(cx);
            });
            let outside = cx.debug_bounds("selected").unwrap();
            assert!(outside.left() > px(150.), "{variant:?} {loaded} {outside:?}");
            cx.update(|w, cx| {
                w.focus_next(cx);
                w.draw(cx).clear(cx);
            });
            let selected = cx.debug_bounds("selected").unwrap();
            assert!(selected.right() <= px(150.), "{variant:?} {loaded} {selected:?}");
            cx.update(|w, cx| {
                dispatch_swipe(gpui::point(px(48.), px(12.)), 500., 0., w, cx);
                w.draw(cx).clear(cx);
                w.refresh();
                w.draw(cx).clear(cx);
            });
            assert_eq!(cx.debug_bounds("selected"), Some(outside), "{variant:?}");
            press(cx, "home");
            press(cx, "end");
            assert_eq!(cx.debug_bounds("selected"), Some(selected), "{variant:?}");
        }
    }
}

#[test]
fn vertical_tabs_scroll_on_their_axis_and_only_auto_activate_new_targets() {
    use crate::{ActiveTheme as _, LayoutDirection, tests::press};
    struct Bar {
        variant: TabVariant,
        picks: Vec<usize>,
    }
    impl Render for Bar {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            TabBar::new("vertical")
                .axis(gpui::Axis::Vertical)
                .with_variant(self.variant)
                .h(px(72.))
                .w(px(128.))
                .default_selected_index(0)
                .activate_on_focus(true)
                .loop_focus(false)
                .children(["first", "skip", "third", "last"].map(|key| {
                    Tab::new()
                        .id(key)
                        .label(key)
                        .disabled(key == "skip")
                        .child(div().size(px(8.)).debug_selector(|| key.into()))
                }))
                .on_select(cx.listener(|bar, &index, _, _| bar.picks.push(index)))
        }
    }
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for variant in VARIANTS {
            let mut app = crate::tests::themed_app();
            app.update(|cx| {
                direction.set_global(cx);
                cx.set_reduce_motion(true);
            });
            let (bar, cx) = app.add_window_view(|_, _| Bar { variant, picks: vec![] });
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                w.focus_next(cx);
            });
            for key in ["up", "right", "down", "end", "down", "end"] {
                press(cx, key);
            }
            let mark = cx.debug_bounds("last").unwrap();
            assert!(
                mark.top() >= px(0.) && mark.bottom() <= px(72.),
                "{variant:?} {direction:?} {mark:?}"
            );
            cx.update(|w, cx| {
                assert_eq!(bar.read(cx).picks, [2, 3]);
                if variant == TabVariant::Underline {
                    let quads = w.painted_quads();
                    let line = quads
                        .iter()
                        .find(|q| q.background.as_solid() == Some(cx.theme().primary))
                        .unwrap();
                    let x = line.bounds.center().x.as_f32() / w.scale_factor();
                    assert_eq!(x < 64., direction.is_rtl());
                    assert!(
                        (line.bounds.center().y.as_f32() / w.scale_factor() - mark.center().y.as_f32()).abs() <= 1.
                    );
                }
            });
            for key in ["up", "home", "space"] {
                press(cx, key);
            }
            cx.update(|_, cx| assert_eq!(bar.read(cx).picks, [2, 3, 2, 0, 0]));
        }
    }
}

#[test]
fn icon_tabs_expose_a_named_panel_and_manual_navigation_only_builds_the_active_content() {
    use crate::{
        IconName,
        tests::{accessibility_nodes, press},
    };
    use std::{cell::RefCell, rc::Rc};
    struct Host(Rc<RefCell<Vec<usize>>>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let built = self.0.clone();
            TabBar::new("settings")
                .axis(gpui::Axis::Vertical)
                .accessibility_label("Settings")
                .child(Tab::new().icon(IconName::Settings).accessibility_label("General"))
                .child(Tab::new().icon(IconName::Lock).label("Access").disabled(true))
                .child(Tab::new().icon(IconName::Folder).label("Files").count(3))
                .panel(move |index, _, _| {
                    built.borrow_mut().push(index);
                    div().size(px(64.)).debug_selector(|| "content".into())
                })
        }
    }
    let mut app = crate::tests::themed_app();
    let built = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = app.add_window_view(|_, _| Host(built.clone()));
    cx.simulate_accessibility_activation();
    let first =
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let tree = accessibility_nodes(w);
            assert!(tree.values().any(|n| n["aria"]["role"] == "TabList"
                && n["aria"]["label"] == "Settings"
                && n["aria"]["orientation"] == "Vertical"));
            assert!(tree.values().any(|n| n["aria"]["role"] == "Tab"
                && n["aria"]["label"] == "General"
                && n["aria"]["selected"] == true));
            assert!(
                tree.values()
                    .any(|n| n["aria"]["role"] == "TabPanel" && n["aria"]["label"] == "General")
            );
            w.focus_next(cx);
            w.focused(cx).unwrap()
        });
    press(cx, "down");
    assert!(built.borrow().iter().all(|&index| index == 0));
    press(cx, "enter");
    assert_eq!(built.borrow().last(), Some(&2));
    assert!(!built.borrow().contains(&1));
    cx.update(|w, cx| {
        let tree = accessibility_nodes(w);
        let mut panels = tree.values().filter(|n| n["aria"]["role"] == "TabPanel");
        assert_eq!(panels.next().unwrap()["aria"]["label"], "Files");
        assert!(panels.next().is_none());
        let last = w.focused(cx).unwrap();
        assert_ne!(last, first);
        w.focus_next(cx);
        let panel = w.focused(cx).unwrap();
        assert_ne!(panel, last);
        assert_ne!(panel, first);
        w.focus_prev(cx);
        assert_eq!(w.focused(cx), Some(last));
    });
    assert!(cx.debug_bounds("content").unwrap().left() > px(0.));
}
