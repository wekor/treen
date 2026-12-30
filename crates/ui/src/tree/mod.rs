//! Tree presentation and row menus. Treen Base owns data, focus, keyboard navigation and selection.
//! A stable node ID identifies a row even when other branches change the visible indices.

use std::cell::RefCell;
use std::rc::Rc;

use crate::ActiveTheme as _;
use crate::menu::{MenuOrigin, PopupMenu, ShowContextMenu, context_menu_source, open_context_menu_for};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::{scroll_bounce, tree as base};

pub use treen_base::{TreeEntry, TreeEvent, TreeItem, TreeModel, TreeState, tree::disclosure};

use crate::ScrollableElement as _;

type RenderItem = dyn Fn(usize, &TreeEntry, bool, &mut Window, &mut App) -> ListItem;
type MenuBuilder = dyn Fn(usize, &TreeEntry, PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu;
type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// The picked row, and where it is drawn.
type PickedRow = (usize, SharedString, Bounds<Pixels>);

/// A tree over `state`, each row drawn by `render_item`.
pub fn tree<R>(state: &Entity<TreeState>, render_item: R) -> Tree
where
    R: Fn(usize, &TreeEntry, bool, &mut Window, &mut App) -> ListItem + 'static,
{
    Tree {
        state: state.clone(),
        style: StyleRefinement::default(),
        render_item: Box::new(render_item),
        label: None,
        toggle_on_click: true,
        menu: None,
    }
}

/// A virtualized tree of expandable rows with keyboard navigation.
#[derive(IntoElement)]
#[must_use]
pub struct Tree {
    state: Entity<TreeState>,
    style: StyleRefinement,
    render_item: Box<RenderItem>,
    label: Option<SharedString>,
    toggle_on_click: bool,
    menu: Option<Rc<MenuBuilder>>,
}

impl Tree {
    /// Name the tree for assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Turn this off when the row contains its own disclosure button.
    pub fn toggle_on_click(mut self, toggle: bool) -> Self {
        self.toggle_on_click = toggle;
        self
    }

    /// Open a row's menu on right click or Shift+F10 on the active row.
    pub fn context_menu<F>(mut self, f: F) -> Self
    where
        F: Fn(usize, &TreeEntry, PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    {
        self.menu = Some(Rc::new(f));
        self
    }
}

impl Styled for Tree {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn open_row_menu(
    state: &Entity<TreeState>,
    ix: usize,
    id: &SharedString,
    origin: MenuOrigin,
    build: &MenuBuilder,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let Some(entry) = state.read(cx).actionable_entry(ix, id).cloned() else {
        return false;
    };
    let menu = PopupMenu::build(window, cx, |m, window, cx| build(ix, &entry, m, window, cx));
    open_context_menu_for(origin, menu, Some((state.entity_id(), id.clone())), window, cx)
}

impl RenderOnce for Tree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        let tree = state.read(cx);
        let list = tree.scroll_handle().clone();
        let count = tree.len();
        let selection = tree.selection();
        let active = selection.active;
        let focus_visible = crate::focus_visible(&tree.focus_handle(cx), window);
        let source = context_menu_source(state.entity_id(), window, cx);
        let mut root = base::root(&state, window, cx)
            .relative()
            .size_full()
            .when_some(self.label, |d, name| d.aria_label(name));
        root.style().refine(&self.style);
        let picked = self
            .menu
            .as_ref()
            .and(active)
            .map(|_| Rc::new(RefCell::new(None::<PickedRow>)));
        if let (Some(menu), Some(anchor)) = (self.menu.clone(), picked.clone()) {
            let tree = state.clone();
            root = root.on_action(move |_: &ShowContextMenu, window, cx| {
                let opened = anchor.borrow().as_ref().is_some_and(|(ix, id, bounds)| {
                    tree.read(cx).active_index() == Some(*ix)
                        && open_row_menu(
                            &tree,
                            *ix,
                            id,
                            MenuOrigin::Keyboard(bounds.bottom_left()),
                            menu.as_ref(),
                            window,
                            cx,
                        )
                });
                if !opened {
                    cx.propagate();
                }
            });
        }
        let rows = list
            .render("entries", count, move |ix, window, cx| {
                let Some(entry) = state.read(cx).entry(ix).cloned() else {
                    return div().into_any_element();
                };
                let is_selected = selection.selected == Some(ix);
                let is_active = active == Some(ix);
                let item = (self.render_item)(ix, &entry, is_selected, window, cx)
                    .disabled(entry.is_disabled())
                    .selected(is_selected)
                    .secondary_selected(source.as_ref() == Some(&entry.item().id));
                let mut row = selection
                    .row(&state, ix, &entry, self.toggle_on_click)
                    .relative()
                    .when(is_active && !is_selected && focus_visible, |row| {
                        row.shadow(crate::focus_ring(cx))
                    })
                    .child(item);
                if let Some(menu) = &self.menu
                    && !entry.is_disabled()
                {
                    let id = entry.item().id.clone();
                    if is_active && let Some(picked) = &picked {
                        let (picked, key) = (picked.clone(), id.clone());
                        row = row.child(crate::layout::measure_bounds(move |bounds, _, _| {
                            *picked.borrow_mut() = Some((ix, key, bounds));
                        }));
                    }
                    let (tree, menu) = (state.clone(), menu.clone());
                    row = row.on_mouse_down(MouseButton::Right, move |e, window, cx| {
                        if open_row_menu(
                            &tree,
                            ix,
                            &id,
                            MenuOrigin::Pointer(e.position),
                            menu.as_ref(),
                            window,
                            cx,
                        ) {
                            window.prevent_default();
                            cx.stop_propagation();
                        }
                    });
                }
                treen_base::control_root(row, entry.is_disabled())
            })
            .size_full();
        root.child(scroll_bounce("bounce", &list, rows))
            .vertical_scrollbar(&list)
    }
}

/// A selectable row in a list or tree.
#[derive(IntoElement)]
#[must_use]
pub struct ListItem {
    base: Stateful<Div>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
    on_click: Option<OnClick>,
    disabled: bool,
    selected: bool,
    secondary_selected: bool,
}

impl ListItem {
    /// Create a list row with a stable interaction ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            base: div().id(id),
            style: StyleRefinement::default(),
            children: Vec::new(),
            on_click: None,
            disabled: false,
            selected: false,
            secondary_selected: false,
        }
    }

    /// Handle activation of this row.
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    /// Prevent activation and suppress hover feedback.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Apply the selected appearance.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Outline the row while its context menu is open.
    pub fn secondary_selected(mut self, on: bool) -> Self {
        self.secondary_selected = on;
        self
    }
}

impl Styled for ListItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for ListItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ListItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let active = self.selected || self.secondary_selected;
        let can = !self.disabled;
        let (accent, accent_fg) = (t.accent, t.accent_foreground);
        let ring = t.primary.opacity(0.3);
        let mut row = self
            .base
            .relative()
            .flex()
            .items_center()
            .gap(t.space().s4)
            .py(t.space().s4)
            .px(t.space().s8)
            .rounded(t.radius().r8)
            .text_sm()
            .text_color(t.foreground);
        row.style().refine(&self.style);
        let row = row
            .when(can, |d| {
                d.when_some(self.on_click, |d, f| d.on_click(f))
                    // Keep hover tracking active so selecting the row clears its previous tint.
                    .hover(move |s| if active { s } else { s.bg(accent) })
            })
            .when(!can, |d| d.text_color(t.muted_foreground))
            .child(div().w_full().children(self.children))
            .when(can && self.selected, |d| d.bg(accent).text_color(accent_fg))
            .when(can && self.secondary_selected, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(t.radius().r8)
                        .border_1()
                        .border_color(ring),
                )
            });
        treen_base::control_root(row, self.disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::{ListItem, TreeItem, TreeState, tree};
    use crate::tests::{accessibility_nodes, themed_app};
    use gpui::{
        AppContext, Context, Entity, IntoElement, ParentElement, Render, ScrollStrategy, Styled, Window, div, px,
    };
    use std::{cell::Cell, rc::Rc};

    struct Sample {
        state: Entity<TreeState>,
        calls: Rc<Cell<usize>>,
    }

    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let calls = self.calls.clone();
            div().w(px(220.)).h(px(128.)).child(
                tree(&self.state, move |i, entry, _, _, _| {
                    calls.set(calls.get() + 1);
                    ListItem::new(i).h(px(32.)).child(entry.item().label.clone())
                })
                .accessibility_label("Files"),
            )
        }
    }

    #[test]
    fn keyboard_row_menu_skips_disabled_items_and_confirms_the_first_action() {
        use crate::{
            menu::{PopupMenuItem, context_menus},
            tests::press,
        };

        struct Files(Entity<TreeState>, Rc<Cell<usize>>);
        impl Render for Files {
            fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let hits = self.1.clone();
                let files = tree(&self.0, |i, e, _, _, _| ListItem::new(i).child(e.item().label.clone())).context_menu(
                    move |_, _, menu, _, _| {
                        let hits = hits.clone();
                        menu.item(PopupMenuItem::new("Unavailable").disabled(true))
                            .separator()
                            .item(PopupMenuItem::new("Open").on_click(move |_, _, _| hits.set(hits.get() + 1)))
                    },
                );
                div().size_full().child(files).children(context_menus(w, cx))
            }
        }

        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, cx| {
            Files(
                cx.new(|cx| TreeState::new(cx).items(vec![TreeItem::new("file", "File")])),
                Rc::default(),
            )
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            view.read(cx).0.clone().update(cx, |s, cx| {
                s.focus(w, cx);
                s.set_selected_index(Some(0), cx);
            });
            w.draw(cx).clear(cx);
        });
        press(cx, "shift-f10");
        cx.update(|w, cx| assert!(context_menus(w, cx).is_some()));
        press(cx, "enter");
        cx.update(|w, cx| {
            assert_eq!(view.read(cx).1.get(), 1);
            assert!(context_menus(w, cx).is_none());
        });
    }

    #[test]
    fn keyboard_navigation_continues_from_the_folded_ancestor_of_the_selection() {
        use crate::tests::press;
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, cx| Sample {
            state: cx.new(|cx| {
                TreeState::new(cx).items(vec![
                    TreeItem::new("before", "Before"),
                    TreeItem::new("parent", "Parent")
                        .expanded(true)
                        .child(TreeItem::new("child", "Child")),
                    TreeItem::new("skip", "Skip").disabled(true),
                    TreeItem::new("after", "After"),
                ])
            }),
            calls: Rc::default(),
        });
        cx.simulate_accessibility_activation();
        let state = cx.update(|window, cx| {
            let state = view.read(cx).state.clone();
            state.update(cx, |tree, cx| {
                tree.focus(window, cx);
                tree.set_selected_index(Some(2), cx);
                tree.set_expanded(1, false, cx);
                assert_eq!(tree.selected_index(), None);
            });
            window.draw(cx).clear(cx);
            let tree: serde_json::Value = serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
            let active = &tree["nodes"][tree["active_descendant_focus"].as_str().unwrap()]["aria"];
            assert_eq!(active["label"], "Parent");
            assert_eq!(active["selected"], false);
            state
        });
        press(cx, "right");
        cx.update(|window, cx| {
            assert_eq!(
                state.read(cx).selected_item().map(|item| item.id.as_ref()),
                Some("child")
            );
            state.update(cx, |tree, cx| tree.set_expanded(1, false, cx));
            window.draw(cx).clear(cx);
        });
        press(cx, "down");
        cx.update(|_, cx| assert_eq!(state.read(cx).selected_item().unwrap().id, "after"));
    }

    #[test]
    fn virtual_rows_report_level_and_sibling_positions_without_building_the_whole_tree() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, cx| {
            let items = (1..=10_000).map(|n| TreeItem::new(n.to_string(), format!("File {n}")).disabled(n == 1));
            Sample {
                state: cx.new(|cx| {
                    TreeState::new(cx).items(vec![TreeItem::new("files", "Files").expanded(true).children(items)])
                }),
                calls: Rc::default(),
            }
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            let state = view.read(cx).state.clone();
            let calls = view.read(cx).calls.clone();
            for index in [0, 10_000] {
                state.update(cx, |s, cx| {
                    s.set_selected_index(Some(index), cx);
                    s.scroll_to_item(index, ScrollStrategy::Nearest);
                });
                calls.set(0);
                w.refresh();
                w.draw(cx).clear(cx);
                let count = calls.get();
                eprintln!("10,001 nodes, 128 px viewport, selected row {index}, {count} row builds");
                assert!(
                    (4..=6).contains(&count),
                    "expected four rows plus measurement, got {count}"
                );
                let nodes = accessibility_nodes(w);
                let rows: Vec<_> = nodes
                    .values()
                    .map(|n| &n["aria"])
                    .filter(|a| a["role"] == "TreeItem")
                    .collect();
                assert_eq!(rows.len(), 4);
                let selected = rows.iter().find(|a| a["selected"] == true).unwrap();
                assert_eq!(selected["level"], if index == 0 { 1 } else { 2 }, "{selected}");
                if index == 0 {
                    assert_eq!(selected["expanded"], true);
                    let disabled = rows.iter().find(|a| a["label"] == "File 1").unwrap();
                    assert!(disabled["on_action"].is_null());
                    assert!(
                        rows.iter()
                            .any(|a| a["label"] == "File 2" && a["on_action"][0] == "Click")
                    );
                } else {
                    assert_eq!(selected["label"], "File 10000");
                    assert_eq!(selected["position_in_set"], 10_000);
                    assert_eq!(selected["size_of_set"], 10_000);
                }
            }
        });
    }

    #[test]
    fn a_disabled_row_cancels_pending_selection_and_custom_clicks() {
        use crate::tests::click_across_disable;
        use gpui::{Modifiers, point};

        struct Files(Entity<TreeState>, Rc<Cell<usize>>);
        impl Render for Files {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let clicks = self.1.clone();
                let state = self.0.clone();
                tree(&self.0, move |index, entry, _, _, _| {
                    let clicks = clicks.clone();
                    ListItem::new(index)
                        .h(px(32.))
                        .child(super::disclosure(&state, entry).size(px(24.)))
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                })
                .toggle_on_click(false)
                .w(px(240.))
                .h(px(128.))
            }
        }

        let mut app = themed_app();
        let items = |disabled| vec![TreeItem::new("main", "Main").folder(true).disabled(disabled)];
        let (view, cx) =
            app.add_window_view(|_, cx| Files(cx.new(|cx| TreeState::new(cx).items(items(false))), Rc::default()));
        let state = cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            view.read(cx).0.clone()
        });
        let arrow = point(px(16.), px(16.));
        click_across_disable(cx, &state, arrow, |tree, disabled, cx| {
            tree.set_items(items(disabled), cx)
        });
        cx.update(|_, cx| assert!(!state.read(cx).entry(0).unwrap().is_expanded()));
        cx.simulate_click(arrow, Modifiers::default());
        cx.update(|w, cx| {
            assert!(state.read(cx).entry(0).unwrap().is_expanded());
            w.draw(cx).clear(cx);
        });
        let at = point(px(80.), px(16.));
        click_across_disable(cx, &state, at, |tree, disabled, cx| tree.set_items(items(disabled), cx));
        cx.update(|_, cx| {
            assert_eq!((state.read(cx).selected_index(), view.read(cx).1.get()), (None, 0));
        });
        cx.simulate_click(at, Modifiers::default());
        cx.update(|_, cx| {
            assert_eq!((state.read(cx).selected_index(), view.read(cx).1.get()), (Some(0), 1));
        });
    }
}
