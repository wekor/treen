use super::*;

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
