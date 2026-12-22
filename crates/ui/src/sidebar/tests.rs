use super::{Sidebar, SidebarItem};
use crate::tests::{accessibility_nodes, press, themed_app};
use crate::{ActiveTheme as _, IconName, Size};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, IntoElement, Modifiers, ParentElement, Pixels, Render, ScrollDelta, ScrollEvent, ScrollHandle, Styled,
    Window, canvas, div, point, px,
};
use std::{cell::Cell, rc::Rc};
use treen_base::test_support::key_down;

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
                    assert!(width - cx.theme().space().sm * 2. >= px(16.));
                })
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Rail);
    for (height, padding) in [(32., 8.), (48., 8.), (48., 20.)] {
        cx.update(|w, cx| {
            let mut cfg = treen_theme::ThemeConfig::default();
            cfg.tokens.control.md.height = px(height);
            cfg.tokens.spacing.sm = px(padding);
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
                    let inset = if index == 1 { px(0.) } else { cx.theme().space().sm };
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

#[derive(Default)]
struct Navigation {
    rows: Vec<&'static str>,
    collapsed: bool,
    files_disabled: bool,
    opened: Vec<&'static str>,
    scroll: ScrollHandle,
}

impl Render for Navigation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let destination = |name: &'static str| {
            SidebarItem::new(name, name)
                .icon(IconName::Folder)
                .active(name == "Files")
                .disabled(name == "Locked" || (name == "Files" && self.files_disabled))
                .on_click(cx.listener(move |this, _, _, _| this.opened.push(name)))
        };
        Sidebar::new("nav")
            .accessibility_label("Workspace")
            .collapsed(self.collapsed)
            .track_scroll(&self.scroll)
            .h(px(188.))
            .group("Project", self.rows.iter().copied().map(destination))
            .child(div().h(px(120.)))
            .item(destination("Archive").badge("3"))
            .footer(
                Sidebar::toggle_button("toggle", self.collapsed).on_click(cx.listener(|this, _, _, cx| {
                    this.collapsed = !this.collapsed;
                    cx.notify();
                })),
            )
    }
}

#[test]
fn an_item_can_be_prepared_before_the_frame_that_displays_it() {
    struct Deferred(Option<SidebarItem>);

    impl Render for Deferred {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let next = SidebarItem::new("files", "Files").icon(IconName::Folder);
            Sidebar::new("nav").items(self.0.replace(next))
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Deferred(None));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.refresh();
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        assert!(nodes.values().any(|node| node["aria"]["label"] == "Files"));
    });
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
            let inset = cx.theme().space().sm;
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

#[test]
fn navigation_skips_disabled_rows_and_headings_and_only_commits_on_activation() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Navigation {
        rows: vec!["Inbox", "Locked", "Files"],
        ..Default::default()
    });
    let scroll = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        view.read(cx).scroll.clone()
    });
    cx.simulate_click(scroll.bounds_for_item(2).unwrap().center(), Modifiers::default());
    cx.update(|w, cx| w.focus_next(cx));
    press(cx, "enter");
    press(cx, "up");
    press(cx, "space");
    press(cx, "end");
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).opened, ["Files", "Inbox"]);
        let archive = scroll.bounds_for_item(5).unwrap();
        assert!(scroll.bounds().contains(&(archive.center() + scroll.offset())));
    });
    press(cx, "enter");
    press(cx, "down");
    press(cx, "enter");
    press(cx, "down");
    press(cx, "ctrl-down");
    press(cx, "enter");
    press(cx, "home");
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).opened, ["Files", "Inbox", "Archive", "Inbox", "Files"]);
        assert!(
            scroll
                .bounds()
                .contains(&(scroll.bounds_for_item(1).unwrap().center() + scroll.offset()))
        );
        w.focus_next(cx);
    });
    press(cx, "space");
    cx.update(|_, cx| assert!(view.read(cx).collapsed, "Tab should leave the list for the footer"));
}

#[test]
fn disabling_the_focused_destination_blocks_activation_but_allows_arrow_navigation() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Navigation {
        rows: vec!["Inbox", "Files", "Locked", "Drafts"],
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        view.update(cx, |nav, cx| {
            nav.files_disabled = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    press(cx, "enter");
    press(cx, "down");
    press(cx, "space");
    cx.update(|_, cx| assert_eq!(view.read(cx).opened, ["Drafts"]));
}

#[test]
fn reordering_and_collapsing_preserve_focus_and_accessible_names_by_id() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Navigation {
        rows: vec!["Files", "Inbox"],
        ..Default::default()
    });
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    press(cx, "down");
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        let focus = w.focused(cx).unwrap();
        let width = view.read(cx).scroll.bounds().size.width;
        view.update(cx, |nav, cx| {
            nav.rows = vec!["Inbox", "Locked", "Files"];
            nav.collapsed = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert!(focus.is_focused(w));
        assert!(view.read(cx).scroll.bounds().size.width < width);
        let nodes = accessibility_nodes(w);
        let named = |name: &str| nodes.values().map(|n| &n["aria"]).find(|a| a["label"] == name).unwrap();
        assert_eq!(named("Workspace")["role"], "Navigation");
        assert_eq!(named("Project")["role"], "Heading");
        assert_eq!(named("Files")["selected"], true);
        assert_eq!(named("Inbox")["selected"], false);
        assert_eq!(named("Archive")["role"], "Button");
        assert_eq!(named("Archive")["description"], "3");
        assert_eq!(named(crate::tr("sidebar.expand"))["expanded"], false);
    });
    press(cx, "enter");
    press(cx, "down");
    press(cx, "enter");
    cx.update(|_, cx| assert_eq!(view.read(cx).opened, ["Inbox", "Files"]));
}

#[test]
fn collapsing_a_group_keeps_the_focused_row_in_view() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Navigation {
        rows: vec!["One", "Two", "Three", "Four", "Five", "Files"],
        ..Default::default()
    });
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
    });
    press(cx, "home");
    cx.update(|w, cx| {
        let scroll = view.read(cx).scroll.clone();
        let visible = || {
            scroll
                .bounds()
                .contains(&(scroll.bounds_for_item(1).unwrap().center() + scroll.offset()))
        };
        assert!(visible());
        view.update(cx, |nav, cx| {
            nav.collapsed = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert!(visible());
    });
}

#[test]
fn tab_reveals_an_offscreen_destination_without_overriding_manual_scroll() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Navigation {
        rows: vec!["One", "Two", "Three", "Four", "Five", "Files"],
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let scroll = view.read(cx).scroll.clone();
        let active = scroll.bounds_for_item(6).unwrap();
        assert!(!scroll.bounds().contains(&active.center()));
        w.focus_next(cx);
        w.draw(cx).clear(cx);
        assert!(scroll.bounds().contains(&(active.center() + scroll.offset())));
        scroll.set_offset(Default::default());
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(scroll.offset().y, px(0.));
    });
    press(cx, "end");
    cx.update(|w, cx| {
        let scroll = view.read(cx).scroll.clone();
        scroll.set_offset(Default::default());
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(scroll.offset().y, px(0.));
    });
    press(cx, "end");
    cx.update(|_, cx| {
        let scroll = &view.read(cx).scroll;
        assert_eq!(scroll.offset().y, -scroll.max_offset().y);
    });
}

struct LongNavigation {
    pages: Rc<[SidebarItem]>,
    active: Option<usize>,
    opened: Vec<usize>,
    collapsed: bool,
}

impl LongNavigation {
    fn new(cx: &mut Context<Self>) -> Self {
        let pages = (0..500usize)
            .map(|i| {
                SidebarItem::new(i, format!("Page {i}"))
                    .icon(IconName::Folder)
                    .active(i == 400)
                    .disabled(matches!(i, 0 | 401 | 499))
                    .on_click(cx.listener(move |s, _, _, _| s.opened.push(i)))
            })
            .collect();
        Self {
            pages,
            active: None,
            opened: Vec::new(),
            collapsed: false,
        }
    }
}

impl Render for LongNavigation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Sidebar::virtualized("projects", self.pages.clone())
            .when_some(self.active, |s, index| s.active_index(index))
            .accessibility_label("Projects")
            .collapsed(self.collapsed)
            .h(px(222.))
            .footer(
                Sidebar::toggle_button("toggle", self.collapsed).on_click(cx.listener(|s, _, _, cx| {
                    s.collapsed = !s.collapsed;
                    cx.notify();
                })),
            )
    }
}

fn mounted_pages(window: &Window) -> Vec<usize> {
    let mut pages: Vec<_> = accessibility_nodes(window)
        .values()
        .filter_map(|n| n["aria"]["label"].as_str()?.strip_prefix("Page ")?.parse().ok())
        .collect();
    pages.sort_unstable();
    pages
}

#[test]
fn virtual_navigation_enters_at_the_active_page_and_reveals_offscreen_targets() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| LongNavigation::new(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let pages = mounted_pages(w);
        assert!(pages.contains(&0) && pages.len() < 10, "{pages:?}");
        w.focus_next(cx);
        w.draw(cx).clear(cx);
        let pages = mounted_pages(w);
        assert!(pages.contains(&399) && pages.contains(&400), "{pages:?}");
        let nodes = accessibility_nodes(w);
        let current = nodes
            .values()
            .map(|node| &node["aria"])
            .find(|a| a["selected"] == true)
            .unwrap();
        assert_eq!(current["position_in_set"], 401);
        assert_eq!(current["size_of_set"], 500);
    });
    press(cx, "enter");
    press(cx, "down");
    press(cx, "ctrl-down");
    press(cx, "space");
    press(cx, "end");
    cx.update(|w, cx| {
        let pages = mounted_pages(w);
        assert!(pages.contains(&497) && pages.contains(&498), "{pages:?}");
        assert_eq!(view.read(cx).opened, [400, 402]);
    });
    press(cx, "enter");
    press(cx, "down");
    press(cx, "space");
    press(cx, "up");
    press(cx, "enter");
    press(cx, "home");
    press(cx, "enter");
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).opened, [400, 402, 498, 1, 498, 1]);
        w.focus_next(cx);
    });
    press(cx, "space");
    cx.update(|_, cx| assert!(view.read(cx).collapsed));
}

#[test]
fn virtual_navigation_preserves_identity_across_reorder_collapse_and_disable() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| LongNavigation::new(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
    });
    press(cx, "end");
    cx.update(|w, cx| {
        let focus = w.focused(cx).unwrap();
        view.update(cx, |s, cx| {
            s.collapsed = true;
            Rc::make_mut(&mut s.pages).reverse();
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert!(focus.is_focused(w));
        let pages = mounted_pages(w);
        assert!(pages.contains(&497) && pages.contains(&498), "{pages:?}");
    });
    press(cx, "enter");
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            let rows = Rc::make_mut(&mut s.pages);
            rows[1] = rows[1].clone().disabled(true);
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    press(cx, "enter");
    press(cx, "down");
    press(cx, "space");
    cx.update(|_, cx| assert_eq!(view.read(cx).opened, [498, 497]));
}

#[test]
fn virtual_navigation_keeps_a_scrolled_out_button_operable_without_snapping_back() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| LongNavigation::new(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
    });
    press(cx, "home");
    let keystroke = key_down(cx, "space");
    cx.simulate_event(ScrollEvent {
        position: point(px(40.), px(52.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-400.))),
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let pages = mounted_pages(w);
        assert!(!pages.contains(&0) && pages.iter().any(|&i| i > 10), "{pages:?}");
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    press(cx, "enter");
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).opened, [1, 1]);
        assert!(!mounted_pages(w).contains(&0));
    });
    press(cx, "home");
    cx.update(|w, _| assert!(mounted_pages(w).contains(&2)));
}

#[test]
fn virtual_navigation_keeps_a_pending_activation_when_the_theme_changes_row_height() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| LongNavigation::new(cx));
    let focus = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
        w.focused(cx).unwrap()
    });
    let keystroke = key_down(cx, "space");
    for height in [48., 28.] {
        cx.update(|w, cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.control.md.height = px(height);
            config.resolve().unwrap().install(cx);
            w.draw(cx).clear(cx);
            assert!(focus.is_focused(w));
            assert!(view.read(cx).opened.is_empty());
        });
    }
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.update(|_, cx| assert_eq!(view.read(cx).opened, [400]));
}

#[test]
fn virtual_navigation_skips_an_empty_or_disabled_list_and_respects_controlled_selection() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| LongNavigation::new(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        view.update(cx, |s, cx| {
            s.active = Some(490);
            cx.notify();
        });
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        let selected = nodes
            .values()
            .map(|n| &n["aria"])
            .filter(|a| a["selected"] == true)
            .map(|a| a["label"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(selected, ["Page 490"]);
    });
    press(cx, "space");
    cx.update(|_, cx| assert_eq!(view.read(cx).opened, [490]));
    for count in [1, 0] {
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                s.pages = s.pages[..count].to_vec().into();
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert_eq!(mounted_pages(w).len(), count);
            w.blur(cx);
            w.focus_next(cx);
            w.draw(cx).clear(cx);
        });
        press(cx, "enter");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).opened, [490]);
            assert_eq!(view.read(cx).collapsed, count == 1);
        });
    }
}

mod nested;
mod sections;
mod suffix;
