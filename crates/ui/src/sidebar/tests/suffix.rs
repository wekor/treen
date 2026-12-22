use super::*;
use crate::{Button, LayoutDirection, Sizable as _};
use gpui::{InteractiveElement as _, RenderOnce};

#[derive(Clone, IntoElement)]
struct Mark(&'static str);

impl RenderOnce for Mark {
    fn render(self, _: &mut Window, _: &mut gpui::App) -> impl IntoElement {
        div().debug_selector(move || self.0.into()).size(px(12.))
    }
}

#[test]
fn a_suffix_follows_the_label_before_the_chevron_and_shares_the_badge_slot() {
    #[derive(Default)]
    struct Menu {
        scroll: ScrollHandle,
        clicks: usize,
    }
    impl Render for Menu {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Sidebar::new("menu")
                .track_scroll(&self.scroll)
                .w(px(188.))
                .item(
                    SidebarItem::new("project", "A very long label that should truncate before the suffix")
                        .default_expanded(true)
                        .badge("old")
                        .suffix(Mark("branch"))
                        .on_click(cx.listener(|this, _, _, _| this.clicks += 1))
                        .child(SidebarItem::new("page", "Page").suffix(Mark("replaced")).badge("3")),
                )
                .item(
                    SidebarItem::new("locked", "Locked")
                        .disabled(true)
                        .suffix(Mark("lock"))
                        .on_click(cx.listener(|this, _, _, _| this.clicks += 10)),
                )
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Menu::default());
    cx.simulate_accessibility_activation();
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let row = cx.update(|w, cx| {
            direction.set_global(cx);
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let rows = nodes.values().map(|n| &n["aria"]);
            assert!(!rows.clone().any(|a| a["description"] == "old"));
            assert!(rows.clone().any(|a| a["label"] == "Page" && a["description"] == "3"));
            view.read(cx).scroll.bounds_for_item(0).unwrap()
        });
        assert!(cx.debug_bounds("replaced").is_none());
        let branch = cx.debug_bounds("branch").unwrap();
        let lock = cx.debug_bounds("lock").unwrap();
        assert_eq!(branch.size.width, px(12.));
        assert_eq!(branch.center().y, row.center().y);
        let offset = |x| {
            if direction.is_rtl() {
                row.right() - x
            } else {
                x - row.left()
            }
        };
        assert!(offset(branch.center().x) > row.size.width / 2.);
        assert!(offset(branch.center().x) < offset(lock.center().x));
        cx.simulate_click(lock.center(), Modifiers::default());
        cx.simulate_click(branch.center(), Modifiers::default());
    }
    cx.update(|_, cx| assert_eq!(view.read(cx).clicks, 2));
}

#[test]
fn a_virtual_snapshot_rebuilds_custom_elements_and_skips_them_on_the_rail() {
    struct Menu {
        items: Rc<[SidebarItem]>,
        rail: bool,
    }
    impl Render for Menu {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Sidebar::virtualized("pages", self.items.clone())
                .collapsed(self.rail)
                .h(px(140.))
        }
    }
    let mut app = themed_app();
    let draws = Rc::new(Cell::new(0));
    let items = (0..100usize)
        .map(|i| {
            let draws = draws.clone();
            SidebarItem::new(i, "Page").suffix_fn(move |_, cx| {
                draws.set(draws.get() + 1);
                div().size(px(6.)).rounded_full().bg(cx.theme().destructive)
            })
        })
        .collect();
    let (view, cx) = app.add_window_view(|_, _| Menu { items, rail: false });
    for rail in [false, false, true, false] {
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            view.update(cx, |menu, _| menu.rail = rail);
            draws.set(0);
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(draws.get() == 0, rail);
            assert!(draws.get() < 10);
        });
    }
}

#[test]
fn a_button_in_the_suffix_does_not_activate_the_destination() {
    #[derive(Default)]
    struct Menu(Vec<&'static str>);
    impl Render for Menu {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let edit = Rc::new(cx.listener(|this, _, _, _| this.0.push("edit")));
            Sidebar::new("pages").item(
                SidebarItem::new("project", "Project")
                    .on_click(cx.listener(|this, _, _, _| this.0.push("open")))
                    .suffix_fn(move |_, _| {
                        let edit = edit.clone();
                        Button::new("edit")
                            .small()
                            .icon(IconName::Settings)
                            .debug_selector(|| "edit".into())
                            .on_click(move |e, w, cx| edit(e, w, cx))
                    }),
            )
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Menu::default());
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let at = cx.debug_bounds("edit").unwrap().center();
    cx.simulate_click(at, Modifiers::default());
    cx.simulate_click(point(px(64.), at.y), Modifiers::default());
    cx.update(|_, cx| assert_eq!(view.read(cx).0, ["edit", "open"]));
}
