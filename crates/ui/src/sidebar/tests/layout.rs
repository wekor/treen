use super::*;

#[test]
fn a_collapsed_rail_reserves_room_for_icons_and_both_insets() {
    struct Rail;
    impl Render for Rail {
        fn render(&mut self, w: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            w.set_rem_size(px(16.));
            div()
                .flex()
                .h(px(220.))
                .child(
                    Sidebar::new("side")
                        .collapsed(true)
                        .item(SidebarItem::new("ex", "Example").icon(IconName::FileText)),
                )
                .on_children_prepainted(|bounds, w, cx| {
                    let width = bounds[0].size.width;
                    assert_eq!(width, Sidebar::collapsed_width(w, cx));
                    let icon = cx.theme().icon().i16.to_pixels(w.rem_size());
                    assert!(width - cx.theme().space().s8 * 2. >= icon);
                })
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Rail);
    for (height, padding, icon) in [(32., 8., 16.), (48., 8., 16.), (48., 20., 16.), (48., 20., 24.)] {
        cx.update(|w, cx| {
            let mut cfg = treen_theme::ThemeConfig::default();
            cfg.tokens.control.md.height = px(height);
            cfg.tokens.spacing.s8 = px(padding);
            cfg.tokens.icon.i16 = px(icon);
            cfg.resolve().unwrap().install(cx);
            cx.set_reduce_motion(true);
            w.refresh();
            w.draw(cx).clear(cx);
        });
    }
}

#[derive(Default)]
struct Panel {
    collapsed: bool,
    tops: Rc<[Cell<Pixels>; 3]>,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let width = px(if self.collapsed { 64. } else { 168. });
        let marker = |index: usize| {
            let tops = self.tops.clone();
            canvas(
                move |bounds, _, cx| {
                    let inset = if index == 1 { px(0.) } else { cx.theme().space().s8 };
                    assert_eq!(bounds.size.width + inset * 2., width);
                    tops[index].set(bounds.top());
                },
                |_, _, _, _| {},
            )
            .w_full()
            .h(px(24.))
        };
        div().child(
            Sidebar::new("navigation")
                .collapsed(self.collapsed)
                .w(width)
                .h(px(240.))
                .header(marker(0))
                .child(marker(1))
                .child(div().h(px(800.)))
                .footer(marker(2)),
        )
    }
}

#[test]
fn only_the_body_scrolls_and_its_position_survives_a_collapse_cycle() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Panel::default());
    let tops = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        view.read(cx).tops.clone()
    });
    let before = tops.each_ref().map(Cell::get);
    cx.update(|w, cx| {
        let at = point(px(40.), px(120.));
        crate::tests::dispatch_swipe(at, -48., -2., w, cx);
        w.draw(cx).clear(cx);
        assert_eq!(tops.each_ref().map(Cell::get), before);
        crate::tests::dispatch_swipe(at, 0., -80., w, cx);
        w.draw(cx).clear(cx);
    });
    let scrolled = tops.each_ref().map(Cell::get);
    assert!(scrolled[1] < before[1]);
    assert_eq!((scrolled[0], scrolled[2]), (before[0], before[2]));

    for collapsed in [true, false] {
        view.update(cx, |panel, cx| {
            panel.collapsed = collapsed;
            cx.notify();
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }
    assert_eq!(tops.each_ref().map(Cell::get), scrolled);
}

#[test]
fn width_and_group_label_follow_the_same_transition() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Navigation {
        rows: vec!["Files"],
        ..Default::default()
    });
    let clock = cx.executor();
    let half = cx.update(|_, cx| cx.theme().motion_tokens().duration_panel / 2);
    let expanded = (
        Sidebar::DEFAULT_WIDTH,
        cx.update(|_, cx| cx.theme().controls().md.height),
    );
    let mut sample = |collapsed, reduced| {
        cx.update(|w, cx| {
            cx.set_reduce_motion(reduced);
            view.update(cx, |nav, _| nav.collapsed = collapsed);
            w.refresh();
            w.draw(cx).clear(cx);
            let scroll = &view.read(cx).scroll;
            let width = scroll.bounds().size.width;
            let inset = cx.theme().space().s8;
            let heading = scroll.bounds_for_item(0).unwrap();
            let first = scroll.bounds_for_item(1).unwrap();
            assert_eq!(first.top(), heading.bottom());
            // The heading and final item own the top and bottom edges of the group.
            assert_eq!(first.size.height, Size::Medium.control_height(cx.theme()) + inset);
            (width, heading.size.height - inset)
        })
    };
    let rail = (Sidebar::COLLAPSED_WIDTH, px(0.));
    assert_eq!(sample(false, false), expanded);
    assert_eq!(sample(true, false), expanded);
    clock.advance_clock(half);
    assert_eq!(sample(true, false), ((expanded.0 + rail.0) / 2., expanded.1 / 2.));
    clock.advance_clock(half);
    assert_eq!(sample(true, false), rail);
    assert_eq!(sample(false, true), expanded);
}

#[test]
fn hovering_preserves_the_current_page_and_skips_disabled_items() {
    let mut app = themed_app();
    app.update(|cx| {
        let mut config = treen_theme::ThemeConfig::default();
        config.colors.sidebar_accent = config.colors.success;
        config.colors.insert("sidebar-hover", config.colors.info);
        config.resolve().unwrap().install(cx);
    });
    let (view, cx) = app.add_window_view(|_, _| Navigation {
        rows: vec!["Files", "Inbox", "Locked"],
        ..Default::default()
    });
    let centers = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let scroll = &view.read(cx).scroll;
        [1, 2, 3].map(|i| scroll.bounds_for_item(i).unwrap().center())
    });
    for hovered in [1, 0, 2] {
        cx.simulate_mouse_move(centers[hovered], None, Modifiers::default());
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let quads = w.painted_quads();
            let rows_with = |color| {
                centers.map(|center| {
                    quads.iter().any(|q| {
                        q.background.as_solid() == Some(color)
                            && q.bounds.map(|v| px(v.as_f32() / w.scale_factor())).contains(&center)
                    })
                })
            };
            assert_eq!(rows_with(cx.theme().sidebar_accent), [true, false, false]);
            assert_eq!(rows_with(cx.theme().info), [false, hovered == 1, false]);
            assert!(view.read(cx).opened.is_empty());
        });
    }
}

#[test]
fn a_shortcut_switches_from_the_hover_pair_to_the_accent_pair_on_press() {
    struct Shortcut(Rc<Cell<gpui::Hsla>>);

    impl Render for Shortcut {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let ink = self.0.clone();
            let probe = canvas(|_, _, _| (), move |_, (), w, _| ink.set(w.text_style().color)).size_1();
            div().w(px(180.)).child(
                SidebarItem::new("inbox", "Inbox")
                    .on_click(|_, _, _| {})
                    .into_button(false, cx)
                    .child(probe),
            )
        }
    }

    let mut app = themed_app();
    let mut config = treen_theme::ThemeConfig::default();
    config.colors.sidebar_accent_foreground = config.colors.success;
    app.update(|cx| config.clone().resolve().unwrap().install(cx));
    let ink = Rc::<Cell<gpui::Hsla>>::default();
    let (_, cx) = app.add_window_view(|_, _| Shortcut(ink.clone()));
    let at = point(px(60.), px(12.));
    let mods = Modifiers::default();
    cx.simulate_mouse_move(at, None, mods);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert_eq!(ink.get(), config.colors.sidebar_accent_foreground);

    config.colors.insert("sidebar-hover-foreground", config.colors.info);
    cx.update(|w, cx| {
        config.clone().resolve().unwrap().install(cx);
        w.draw(cx).clear(cx);
        assert!(
            w.painted_quads()
                .iter()
                .any(|q| q.background.as_solid() == Some(cx.theme().sidebar_accent))
        );
    });
    assert_eq!(ink.get(), config.colors.info);

    config.colors.insert("sidebar-hover", config.colors.info);
    config
        .colors
        .insert("sidebar-hover-foreground", config.colors.primary_foreground);
    let theme = config.resolve().unwrap();
    cx.update(|w, cx| {
        theme.clone().install(cx);
        w.draw(cx).clear(cx);
        assert!(
            w.painted_quads()
                .iter()
                .any(|q| q.background.as_solid() == Some(theme.info))
        );
    });
    assert_eq!(ink.get(), theme.primary_foreground);
    cx.simulate_mouse_down(at, gpui::MouseButton::Left, mods);
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(
            w.painted_quads()
                .iter()
                .any(|q| q.background.as_solid() == Some(theme.sidebar_accent))
        );
    });
    assert_eq!(ink.get(), theme.sidebar_accent_foreground);
    cx.simulate_mouse_up(at, gpui::MouseButton::Left, mods);
    cx.simulate_mouse_move(point(px(200.), px(80.)), None, mods);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert_eq!(ink.get(), theme.sidebar_foreground);
}
