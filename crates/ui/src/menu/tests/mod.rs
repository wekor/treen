//! Shared menu fixtures for integration tests.

mod hosts;
mod keyboard;
mod layout;
mod pointer;

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    App, Context, Entity, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px,
};

use super::{DropdownMenu, PopupMenu, PopupMenuItem, PopupMenuSub, context_menus, open_context_menu};
use crate::{
    Button,
    tests::{accessibility_nodes, press, themed_app},
};

fn assert_active(window: &Window, label: &str) {
    let tree: serde_json::Value = serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
    let active = tree["active_descendant_focus"].as_str().expect("active menu item");
    assert_eq!(tree["nodes"][active]["aria"]["label"], label);
}

fn wait(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn rest(cx: &mut VisualTestContext, name: &'static str, ms: u64) {
    let at = cx
        .debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} is visible"))
        .center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    wait(cx, ms);
}

fn item(name: &'static str) -> PopupMenuItem {
    PopupMenuItem::element(move |_, _| div().debug_selector(move || name.into()).child(name)).accessibility_label(name)
}

fn submenu(
    name: &'static str,
    build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
) -> PopupMenuSub {
    PopupMenuSub::element(move |_, _| div().debug_selector(move || name.into()).child(name), build)
        .accessibility_label(name)
}

/// Edit, Share ▸ (Email disabled, Link, More ▸ (Deep)), Empty, Delete. Link and Deep count activations.
fn nested(window: &mut Window, cx: &mut App, hits: Rc<Cell<usize>>) -> Entity<PopupMenu> {
    PopupMenu::build(window, cx, move |menu, _, _| {
        menu.item(item("Edit"))
            .item(submenu("Share", move |menu, _, _| {
                let (link, deep) = (hits.clone(), hits.clone());
                menu.item(item("Email").disabled(true))
                    .item(item("Link").on_click(move |_, _, _| link.set(link.get() + 1)))
                    .item(submenu("More", move |menu, _, _| {
                        let deep = deep.clone();
                        menu.item(item("Deep").on_click(move |_, _, _| deep.set(deep.get() + 10)))
                    }))
            }))
            .item(submenu("Empty", |menu, _, _| menu.separator()))
            .item(item("Delete"))
    })
}

struct MenuHost(Entity<PopupMenu>);
impl Render for MenuHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(div().absolute().top_0().left_0().child(self.0.clone()))
    }
}

fn open_nested(app: &mut TestAppContext) -> (Entity<PopupMenu>, Rc<Cell<usize>>, &mut VisualTestContext) {
    let hits = Rc::new(Cell::new(0));
    let (menu, cx) = mount(app, |w, cx| nested(w, cx, hits.clone()));
    (menu, hits, cx)
}

fn mount(
    app: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<PopupMenu>,
) -> (Entity<PopupMenu>, &mut VisualTestContext) {
    app.update(|cx| cx.set_reduce_motion(true));
    let (host, cx) = app.add_window_view(|window, cx| MenuHost(build(window, cx)));
    cx.simulate_accessibility_activation();
    let menu = cx.update(|window, cx| {
        let menu = host.read(cx).0.clone();
        menu.read(cx).state().focus().clone().focus(window, cx);
        window.draw(cx).clear(cx);
        menu
    });
    (menu, cx)
}
