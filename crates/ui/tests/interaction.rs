//! Pointer, focus, and accessibility across redraws through the public component builders.
use gpui::{
    App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, Modifiers,
    MouseButton, ParentElement, Render, Styled, TestAppContext, Window, div, point, px,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use treen_base::test_support::{accessibility_nodes, press};
use treen_ui::tree::{ListItem, TreeItem, TreeState, tree};
use treen_ui::{Button, Select, SelectItem, SelectState, table};

fn app() -> TestAppContext {
    let app = TestAppContext::single();
    app.update(|cx| {
        treen_theme::init(cx);
        treen_base::bind_keys(cx);
        cx.set_reduce_motion(true);
    });
    app
}

fn draw(w: &mut Window, cx: &mut App) {
    w.refresh();
    w.draw(cx).clear(cx);
}

#[test]
fn releasing_after_a_redraw_cannot_pick_a_replacement_option() {
    struct Owner(Entity<SelectState>);
    impl Render for Owner {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(280.)).child(Select::new(&self.0))
        }
    }
    let mut app = app();
    let (v, cx) = app
        .add_window_view(|_, cx| Owner(cx.new(|cx| SelectState::new(vec![SelectItem::new("a", "Alpha")], None, cx))));
    let (s, at) = cx.update(|w, cx| {
        let s = v.read(cx).0.clone();
        s.update(cx, |s, cx| s.open_menu(w, cx));
        draw(w, cx);
        let at = s.read(cx).scroll().bounds().center();
        (s, at)
    });
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.update(|w, cx| {
        s.update(cx, |s, cx| s.set_items(vec![SelectItem::new("b", "Beta")], w, cx));
        draw(w, cx);
        assert_eq!(s.read(cx).selected_value(), None);
        assert!(s.read(cx).is_open());
    });
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    let picked = cx.update(|_, cx| s.read(cx).selected_value().cloned());
    assert_eq!(picked, None, "press on Alpha should not select Beta");
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(
        cx.update(|_, cx| s.read(cx).selected_value().cloned()),
        Some("b".into())
    );
}

#[test]
fn releasing_after_a_redraw_cannot_activate_a_replacement_row() {
    struct Page {
        table: Entity<table::DataTable<usize>>,
        log: Vec<usize>,
    }
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(320.)).h(px(180.)).child(self.table.clone())
        }
    }
    for keyed in [true, false] {
        for mode in [
            table::ViewportMode::Embedded,
            table::ViewportMode::Fit,
            table::ViewportMode::Paged,
        ] {
            let mut app = app();
            let (v, cx) = app.add_window_view(|_, cx| {
                let col = table::Column::new("Value", px(140.), |_: &usize, _| {
                    div().debug_selector(|| "hit".into()).size(px(16.)).into_any_element()
                });
                let table = table::new(vec![col], ("Empty", None), cx);
                table::set_viewport(&table, mode, cx);
                if keyed {
                    table::set_row_id(&table, |&id| id.into(), cx);
                }
                table::set_rows(&table, vec![1], cx);
                table::on_row_click(&table, cx, |this: &mut Page, &id, _, _| this.log.push(id));
                Page { table, log: vec![] }
            });
            cx.update(draw);
            let at = cx.debug_bounds("hit").unwrap().center();
            cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
            cx.update(|w, cx| {
                let t = v.read(cx).table.clone();
                table::set_rows(&t, vec![2], cx);
                draw(w, cx);
                assert!(v.read(cx).log.is_empty());
            });
            cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
            let first = cx.update(|_, cx| v.read(cx).log.clone());
            assert!(first.is_empty(), "{mode:?}, keyed={keyed}, stale activations={first:?}");
            cx.simulate_click(at, Modifiers::default());
            assert_eq!(cx.update(|_, cx| v.read(cx).log.clone()), [2]);
        }
    }
}

#[test]
fn select_search_tracks_highlight_for_accessibility() {
    struct Owner(Entity<SelectState>);
    impl Render for Owner {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(280.))
                .child(Select::new(&self.0).accessibility_label("Team"))
        }
    }
    for search in [false, true] {
        let mut app = app();
        let (v, cx) = app.add_window_view(|_, cx| {
            Owner(cx.new(|cx| {
                SelectState::new(
                    vec![SelectItem::new("a", "Alpha"), SelectItem::new("b", "Beta")],
                    None,
                    cx,
                )
                .searchable(search)
            }))
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            draw(w, cx);
            v.read(cx).0.clone().update(cx, |s, cx| s.open_menu(w, cx));
            draw(w, cx);
        });
        press(cx, "down");
        cx.update(|w, cx| {
            draw(w, cx);
            let s = v.read(cx).0.read(cx);
            assert_eq!(s.highlighted_index(), Some(1));
            let tree: serde_json::Value = serde_json::from_str(&w.debug_a11y_tree_json().unwrap()).unwrap();
            if search {
                let focus = tree["gpui_focus"].as_str().unwrap();
                assert_eq!(tree["nodes"][focus]["aria"]["role"], "EditableComboBox");
            }
            assert!(
                tree["nodes"]
                    .as_object()
                    .unwrap()
                    .values()
                    .any(|node| node["aria"]["role"] == "ListBox")
            );
            let target = tree["active_descendant_focus"]
                .as_str()
                .and_then(|i| tree["nodes"][i]["aria"]["label"].as_str());
            assert_eq!(target, Some("Beta"), "searchable={search}");
        });
    }
}

#[test]
fn a_button_claims_the_primary_press_and_leaves_focus_and_context_clicks_alone() {
    #[derive(Default)]
    struct Host {
        actions: usize,
        row_presses: usize,
        row_clicks: usize,
        context_menus: usize,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            use gpui::StatefulInteractiveElement as _;
            div()
                .id("row")
                .flex()
                .w(px(240.))
                .h(px(48.))
                .on_mouse_down(MouseButton::Left, cx.listener(|s, _, _, _| s.row_presses += 1))
                .on_mouse_down(MouseButton::Right, cx.listener(|s, _, _, _| s.context_menus += 1))
                .on_click(cx.listener(|s, _, _, _| s.row_clicks += 1))
                .child(
                    Button::new("edit")
                        .label("Edit")
                        .debug_selector(|| "edit".into())
                        .on_click(cx.listener(|s, _, _, _| s.actions += 1)),
                )
        }
    }

    let mut app = app();
    let (view, cx) = app.add_window_view(|_, _| Host::default());
    let focus = cx.update(|w, cx| {
        draw(w, cx);
        let handle = cx.focus_handle();
        handle.focus(w, cx);
        handle
    });
    let button = cx.debug_bounds("edit").unwrap();
    let at = button.center();
    let row = point(px(210.), at.y);
    assert!(!button.contains(&row));
    cx.simulate_click(at, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.update(draw);
    cx.simulate_mouse_up(row, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    cx.update(|w, cx| {
        let s = view.read(cx);
        assert_eq!((s.actions, s.row_presses, s.row_clicks, s.context_menus), (1, 0, 0, 1));
        assert!(focus.is_focused(w));
    });
    cx.simulate_click(row, Modifiers::default());
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert_eq!((s.row_presses, s.row_clicks), (1, 1));
    });
}

#[test]
fn a_child_button_does_not_activate_its_table_row() {
    struct Page(Entity<table::DataTable<usize>>, usize);
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(320.)).h(px(180.)).child(self.0.clone())
        }
    }
    for clickable in [true, false] {
        let mut app = app();
        let hits = Rc::new(RefCell::new(Vec::new()));
        let calls = hits.clone();
        let (v, cx) = app.add_window_view(move |_, cx| {
            let col = table::Column::new("Value", px(140.), move |&value: &usize, _| {
                let calls = calls.clone();
                Button::new("child")
                    .label("Run")
                    .debug_selector(|| "hit".into())
                    .on_click(move |_, _, _| calls.borrow_mut().push(value))
                    .into_any_element()
            });
            let table = table::new(vec![col], ("Empty", None), cx);
            table::set_rows(&table, vec![1], cx);
            if clickable {
                table::on_row_click(&table, cx, |this: &mut Page, _, _, _| this.1 += 1);
            }
            Page(table, 0)
        });
        cx.update(draw);
        let at = cx.debug_bounds("hit").unwrap().center();
        cx.simulate_click(at, Modifiers::default());
        assert_eq!(hits.take(), [1]);
        assert_eq!(cx.update(|_, cx| v.read(cx).1), 0);

        // Even when only the cell is interactive it must not inherit a stale press.
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        cx.update(|w, cx| {
            table::set_rows(&v.read(cx).0.clone(), vec![2], cx);
            draw(w, cx);
        });
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        assert!(hits.borrow().is_empty(), "clickable={clickable}");
        cx.simulate_click(at, Modifiers::default());
        assert_eq!(hits.take(), [2]);
        assert_eq!(cx.update(|_, cx| v.read(cx).1), 0);
    }
}

#[test]
fn a_custom_child_can_claim_a_press_across_redraws_in_tables_and_trees() {
    fn child(id: &'static str) -> impl IntoElement {
        div()
            .size(px(24.))
            .debug_selector(move || id.into())
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    }
    struct Host {
        table: Entity<table::DataTable<usize>>,
        tree: Entity<TreeState>,
        clicks: usize,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(320.)).flex().flex_col().child(self.table.clone()).child(
                tree(&self.tree, |ix, _, _, _, _| {
                    ListItem::new(ix).h(px(40.)).child(child("tree-control"))
                })
                .w_full()
                .h(px(120.)),
            )
        }
    }
    let mut app = app();
    let (v, cx) = app.add_window_view(|_, cx| {
        let col = table::Column::new("Value", px(240.), |_: &usize, _| child("cell").into_any_element());
        let table = table::new(vec![col], ("Empty", None), cx);
        table::set_rows(&table, vec![1], cx);
        table::on_row_click(&table, cx, |s: &mut Host, _, _, _| s.clicks += 1);
        let tree = cx.new(|cx| TreeState::new(cx).items(vec![TreeItem::new("id", "Item")]));
        Host { table, tree, clicks: 0 }
    });
    cx.update(draw);
    let rows = ["cell", "tree-control"].map(|id| {
        let bounds = cx.debug_bounds(id).unwrap();
        (bounds.center(), point(bounds.right() + px(32.), bounds.center().y))
    });
    for (child, row) in rows {
        cx.simulate_mouse_down(child, MouseButton::Left, Modifiers::default());
        cx.update(draw);
        cx.simulate_mouse_up(row, MouseButton::Left, Modifiers::default());
    }
    cx.update(|_, cx| {
        let host = v.read(cx);
        assert_eq!(host.clicks, 0);
        assert_eq!(host.tree.read(cx).selected_index(), None);
    });
    for (_, row) in rows {
        cx.simulate_click(row, Modifiers::default());
    }
    cx.update(|_, cx| {
        let host = v.read(cx);
        assert_eq!(host.clicks, 1);
        assert_eq!(host.tree.read(cx).selected_index(), Some(0));
    });
}

#[test]
fn table_actions_have_names_and_typeahead() {
    struct Page(Vec<&'static str>);
    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            use treen_ui::IconName;
            let row = |text: &'static str| {
                let page = cx.entity();
                table::RowAction::new(text, IconName::Copy, move |_, cx| {
                    page.update(cx, |v, _| v.0.push(text))
                })
            };
            div().w(px(220.)).child(table::actions(
                "row-action",
                vec![row("Edit"), row("Warn").warning(), row("Delete").destructive()],
            ))
        }
    }
    let mut app = app();
    let (v, cx) = app.add_window_view(|_, _| Page(Vec::new()));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        draw(w, cx);
        w.focus_next(cx);
        draw(w, cx);
    });
    press(cx, "enter");
    let labels = cx.update(|w, cx| {
        draw(w, cx);
        let tree = accessibility_nodes(w);
        tree.values()
            .map(|n| &n["aria"])
            .filter(|a| a["role"] == "MenuItem" || a["role"] == "Button")
            .map(|a| a["label"].as_str().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    });
    assert_eq!(labels.len(), 4);
    press(cx, "d");
    press(cx, "enter");
    let called = cx.update(|_, cx| v.read(cx).0.clone());
    assert_eq!(called, ["Delete"]);
    assert!(labels.iter().all(|name| !name.is_empty()), "{labels:?}");
    for name in ["Edit", "Warn", "Delete"] {
        assert!(labels.iter().any(|label| label == name));
    }
}

#[derive(Clone, Copy)]
enum Overlay {
    Dialog,
    Menu,
}

fn check_focus_return(overlay: Overlay) {
    use treen_ui::menu::{PopupMenu, PopupMenuItem, context_menus, open_context_menu};
    struct Host {
        field: FocusHandle,
        visible: bool,
    }
    impl Render for Host {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .children(
                    self.visible
                        .then(|| div().id("page").track_focus(&self.field).size(px(24.))),
                )
                .children(treen_ui::modal_layers(w, cx))
                .children(context_menus(w, cx))
        }
    }
    for keep in [true, false] {
        let mut app = app();
        let (v, cx) = app.add_window_view(|_, cx| Host {
            field: cx.focus_handle().tab_stop(true),
            visible: true,
        });
        let target = cx.update(|w, cx| {
            draw(w, cx);
            let target = v.read(cx).field.clone();
            assert!(target.is_rendered(w));
            target.focus(w, cx);
            match overlay {
                Overlay::Dialog => {
                    treen_ui::open_dialog(w, cx, |d, _, _| d.title("Modal").child("Content"));
                }
                Overlay::Menu => {
                    let menu = PopupMenu::build(w, cx, |m, _, _| {
                        m.item(PopupMenuItem::new("Edit").on_click(|_, _, _| {}))
                    });
                    open_context_menu(point(px(70.), px(40.)), menu, w, cx);
                }
            }
            draw(w, cx);
            target
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            v.update(cx, |this, cx| {
                this.visible = keep;
                cx.notify();
            });
            draw(w, cx);
            assert_eq!(target.is_rendered(w), keep);
            assert!(!target.is_focused(w));
        });
        match overlay {
            Overlay::Dialog => cx.update(|w, cx| {
                treen_ui::close_dialog(w, cx);
                draw(w, cx);
            }),
            Overlay::Menu => press(cx, "escape"),
        }
        cx.run_until_parked();
        cx.update(|w, cx| {
            draw(w, cx);
            assert!(context_menus(w, cx).is_none());
            assert_eq!(target.is_focused(w), keep);
        });
    }
}

#[test]
fn dialog_skips_a_removed_target() {
    check_focus_return(Overlay::Dialog);
}

#[test]
fn menu_skips_a_removed_target() {
    check_focus_return(Overlay::Menu);
}

#[test]
fn a_child_button_does_not_select_or_toggle_its_tree_row() {
    struct Files(Entity<TreeState>, Rc<Cell<usize>>);
    impl Render for Files {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let calls = self.1.clone();
            tree(&self.0, move |ix, _, _, _, _| {
                let calls = calls.clone();
                ListItem::new(ix).h(px(48.)).child(
                    Button::new("child")
                        .label("Run")
                        .debug_selector(|| "hit".into())
                        .on_click(move |_, _, _| calls.set(calls.get() + 1)),
                )
            })
            .w(px(250.))
            .h(px(120.))
        }
    }
    let mut app = app();
    let (v, cx) = app.add_window_view(|_, cx| {
        Files(
            cx.new(|cx| TreeState::new(cx).items(vec![TreeItem::new("file", "File").folder(true)])),
            Rc::default(),
        )
    });
    cx.update(draw);
    let at = cx.debug_bounds("hit").unwrap().center();
    cx.simulate_click(at, Modifiers::default());
    cx.update(|_, cx| {
        let host = v.read(cx);
        let tree = host.0.read(cx);
        let actual = (
            host.1.get(),
            tree.selected_index(),
            tree.entry(0).unwrap().is_expanded(),
        );
        assert_eq!(actual, (1, None, false));
    });
}

#[test]
fn tree_disclosure_press_released_over_the_label() {
    use treen_ui::tree::disclosure;
    struct Files(Entity<TreeState>);
    impl Render for Files {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let state = self.0.clone();
            tree(&self.0, move |ix, entry, _, _, _| {
                ListItem::new(ix).h(px(40.)).child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            disclosure(&state, entry)
                                .debug_selector(|| "caret".into())
                                .size(px(24.)),
                        )
                        .child(
                            div()
                                .debug_selector(|| "label".into())
                                .w(px(100.))
                                .h(px(24.))
                                .child("Folder"),
                        ),
                )
            })
            .toggle_on_click(false)
            .w(px(250.))
            .h(px(120.))
        }
    }
    let mut app = app();
    let (v, cx) = app.add_window_view(|_, cx| {
        Files(cx.new(|cx| TreeState::new(cx).items(vec![TreeItem::new("folder", "Folder").folder(true)])))
    });
    cx.update(draw);
    let from = cx.debug_bounds("caret").unwrap().center();
    let to = cx.debug_bounds("label").unwrap().center();
    assert_ne!(from, to);
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.update(draw);
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    cx.update(|_, cx| {
        let tree = v.read(cx).0.read(cx);
        assert_eq!(
            (tree.selected_index(), tree.entry(0).unwrap().is_expanded()),
            (None, false)
        );
    });
}

#[test]
fn dropdown_respects_consumed_arrow() {
    use treen_ui::{DropdownMenu, DropdownMenuItem};
    struct Host(bool);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .capture_key_down(cx.listener(|this, e: &KeyDownEvent, w, _| {
                    if e.keystroke.key == "down" {
                        this.0 = true;
                        w.prevent_default();
                    }
                }))
                .child(
                    Button::new("menu")
                        .label("Menu")
                        .dropdown_menu(|m, _, _| m.item(DropdownMenuItem::new("Open"))),
                )
        }
    }
    let mut app = app();
    let (v, cx) = app.add_window_view(|_, _| Host(false));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        draw(w, cx);
        w.focus_next(cx);
        draw(w, cx);
    });
    press(cx, "down");
    cx.update(|w, cx| {
        draw(w, cx);
        assert!(v.read(cx).0);
        let tree = accessibility_nodes(w);
        let button = tree
            .values()
            .map(|n| &n["aria"])
            .find(|a| a["role"] == "Button")
            .unwrap();
        assert_eq!(button["expanded"], false);
    });
}
