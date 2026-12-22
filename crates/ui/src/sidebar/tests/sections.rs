use super::*;
use gpui::InteractiveElement as _;
use treen_theme::StatusColor;

#[test]
fn section_styles_compose_and_stay_local_in_both_list_modes() {
    struct Sections(bool);
    impl Render for Sections {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            fn style<B>(sidebar: Sidebar<B>) -> Sidebar<B> {
                let marker = |id: &'static str| div().debug_selector(move || id.into()).w_full().h(px(12.));
                sidebar
                    .header_style(|s| s.p(px(12.)))
                    .header(marker("header"))
                    .header_style(|s| s.pl(px(15.)))
                    .content_style(|s| s.px(px(5.)).py(px(4.)))
                    .footer(marker("footer"))
                    .footer_style(|s| s.p_0())
                    .h(px(200.))
            }
            let page = SidebarItem::new("files", "Files").active(true);
            if self.0 {
                style(Sidebar::virtualized("virtual", Rc::from([page]))).into_any_element()
            } else {
                style(Sidebar::new("ordinary").item(page)).into_any_element()
            }
        }
    }
    for virtualized in [false, true] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Sections(virtualized));
        let active = cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.painted_quads()
                .into_iter()
                .find(|q| q.background.as_solid() == Some(cx.theme().sidebar_accent))
                .unwrap()
                .bounds
                .map(|v| px(v.as_f32() / w.scale_factor()))
        });
        let header = cx.debug_bounds("header").unwrap();
        let footer = cx.debug_bounds("footer").unwrap();
        assert_eq!(header.origin, point(px(15.), px(12.)));
        assert_eq!(header.right(), Sidebar::DEFAULT_WIDTH - px(12.));
        assert_eq!(active.origin, point(px(5.), header.bottom() + px(16.)));
        assert_eq!(active.right(), Sidebar::DEFAULT_WIDTH - px(5.));
        assert_eq!(footer.origin, point(px(0.), px(188.)));
        assert_eq!(footer.size.width, Sidebar::DEFAULT_WIDTH);
    }
}

#[test]
fn group_overrides_follow_visible_descendants_without_changing_scroll_indices() {
    #[derive(Default)]
    struct Groups {
        scroll: ScrollHandle,
        opened: Vec<&'static str>,
    }
    impl Render for Groups {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let page = |key: &'static str| {
                SidebarItem::new(key, key).on_click(cx.listener(move |this, _, _, _| this.opened.push(key)))
            };
            Sidebar::new("groups")
                .h(px(150.))
                .track_scroll(&self.scroll)
                .content_style(|s| s.px(px(4.)).gap(px(6.)))
                .group(
                    "Project",
                    [page("Overview")
                        .default_expanded(true)
                        .child(page("Details").active(true))],
                )
                .group_with_style("More", [page("Logs")], |s| {
                    s.py(px(3.)).bg(cx.theme().status(StatusColor::Success).soft)
                })
                .group_style(|s| s.p(px(10.)).bg(cx.theme().status(StatusColor::Destructive).soft))
                .item(page("Outside"))
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Groups::default());
    let (scroll, height) = cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
        let scroll = view.read(cx).scroll.clone();
        let active = w
            .painted_quads()
            .into_iter()
            .find(|q| q.background.as_solid() == Some(cx.theme().sidebar_accent))
            .unwrap()
            .bounds
            .map(|v| px(v.as_f32() / w.scale_factor()));
        assert_eq!(active.right(), Sidebar::DEFAULT_WIDTH - px(14.));
        assert!(
            w.painted_quads()
                .iter()
                .any(|q| q.background.as_solid() == Some(cx.theme().status(StatusColor::Success).soft))
        );
        w.focus_next(cx);
        (scroll, Size::Medium.control_height(cx.theme()))
    });
    let row = |i| scroll.bounds_for_item(i).unwrap();
    assert_eq!(scroll.children_count(), 6);
    assert_eq!(row(0).size.height, height + px(10.));
    assert_eq!(row(1).size.height, height);
    assert_eq!(row(2).size.height, height + px(10.));
    assert_eq!(row(3).top() - row(2).bottom(), px(6.));
    assert_eq!(row(3).size.height, height + px(3.));
    assert_eq!(row(4).size.height, height + px(3.));
    assert_eq!(row(5).top() - row(4).bottom(), px(6.));
    assert_eq!(row(5).size.height, height);
    press(cx, "down");
    press(cx, "enter");
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert_eq!(view.read(cx).opened, ["Logs"]);
        assert!(scroll.bounds().contains(&(row(4).center() + scroll.offset())));
    });
    press(cx, "up");
    press(cx, "left");
    press(cx, "left");
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert_eq!(scroll.children_count(), 5);
    assert_eq!(row(1).size.height, height + px(10.));
    assert_eq!(row(2).size.height, height + px(3.));
    scroll.scroll_to_item(4);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert!(scroll.bounds().contains(&(row(4).center() + scroll.offset())));
}

#[test]
fn a_group_has_one_frame_and_each_row_remains_clickable() {
    #[derive(Default)]
    struct Menu {
        scroll: ScrollHandle,
        opened: Vec<usize>,
    }
    impl Render for Menu {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let pages = (0..3usize).map(|i| {
                SidebarItem::new(i, format!("Page {i}")).on_click(cx.listener(move |this, _, _, _| this.opened.push(i)))
            });
            Sidebar::new("framed")
                .h(px(240.))
                .track_scroll(&self.scroll)
                .group_with_style("Pages", pages, |s| {
                    s.h(px(174.))
                        .p(px(12.))
                        .gap(px(5.))
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().status(StatusColor::Success).soft)
                        .shadow(crate::soft_shadow(cx))
                })
                .group("Other", [])
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Menu::default());
    let targets = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let quads = w.painted_quads();
        let mut frames = quads
            .iter()
            .filter(|q| q.background.as_solid() == Some(cx.theme().status(StatusColor::Success).soft));
        let frame = frames.next().unwrap().bounds.map(|v| px(v.as_f32() / w.scale_factor()));
        assert!(frames.next().is_none());
        assert_eq!(frame.size.height, px(174.));
        let scroll = &view.read(cx).scroll;
        assert_eq!(scroll.children_count(), 5);
        let row = |index| scroll.bounds_for_item(index).unwrap();
        assert_eq!(row(0).top(), frame.top());
        assert_eq!(row(3).bottom(), frame.bottom());
        assert_eq!(row(4).top(), frame.bottom() + cx.theme().space().sm);
        [1, 2, 3].map(|index| row(index).center())
    });
    for target in targets {
        cx.simulate_click(target, Modifiers::default());
    }
    cx.update(|_, cx| assert_eq!(view.read(cx).opened, [0, 1, 2]));
}
