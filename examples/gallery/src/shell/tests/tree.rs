use super::*;

fn open_trees(view: &Entity<Gallery>, w: &mut Window, cx: &mut App) -> [Entity<treen::tree::TreeState>; 6] {
    view.update(cx, |gallery, cx| gallery.open(Some(Component::Tree), w, cx));
    redraw(w, cx);
    view.read(cx)
        .examples
        .trees
        .states
        .each_ref()
        .map(|s| s.get().unwrap().clone())
}

fn tree_point(tree: &Entity<treen::tree::TreeState>, row: usize, x: f32, cx: &App) -> Point<Pixels> {
    let bounds = tree.read(cx).scroll_handle().scroll().bounds();
    point(bounds.left() + px(x), bounds.top() + px(row as f32 * 32. + 16.))
}

#[test]
fn tree_arrows_follow_hierarchy_and_skip_disabled_entries() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        let [expanded, collapsed, _, tree, _, _] = open_trees(&view, w, cx);
        preview(&view, 1, w, cx);
        click(tree_point(&collapsed, 0, 72., cx), w, cx);
        redraw(w, cx);
        assert_eq!(collapsed.read(cx).len(), 3);
        assert_eq!(expanded.read(cx).len(), 4);
        press("right", w, cx);
        assert_eq!(collapsed.read(cx).selected_index(), Some(1));
        press("left", w, cx);
        assert_eq!(collapsed.read(cx).selected_index(), Some(0));
        press("left", w, cx);
        assert_eq!(collapsed.read(cx).len(), 1);
        press("enter", w, cx);
        assert_eq!(collapsed.read(cx).len(), 3);
        preview(&view, 3, w, cx);
        click(tree_point(&tree, 2, 72., cx), w, cx);
        redraw(w, cx);
        assert!(tree.read(cx).selected_index().is_none());
        click(tree_point(&tree, 1, 72., cx), w, cx);
        redraw(w, cx);
        for (key, index) in [("down", 3), ("down", 0), ("up", 3), ("up", 1), ("end", 3), ("home", 0)] {
            press(key, w, cx);
            assert_eq!(tree.read(cx).selected_index(), Some(index), "{key}");
        }
    })
    .unwrap();
}

#[test]
fn tree_arrows_skip_disabled_parents_without_confusing_children_and_descendants() {
    use treen::tree::TreeItem;

    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        let tree = open_trees(&view, w, cx)[0].clone();
        let disabled = TreeItem::new("branch", "Branch")
            .disabled(true)
            .expanded(true)
            .child(TreeItem::new("grandchild", "Grandchild"));
        let root = TreeItem::new("root", "Root")
            .expanded(true)
            .children([disabled, TreeItem::new("sibling", "Sibling")]);
        tree.update(cx, |s, cx| {
            s.set_items(vec![root], cx);
            s.set_selected_index(Some(0), cx);
            s.focus(w, cx);
        });
        redraw(w, cx);
        for (key, target) in [("right", "sibling"), ("up", "grandchild"), ("left", "root")] {
            press(key, w, cx);
            assert_eq!(tree.read(cx).selected_item().unwrap().id, target, "{key}");
        }
    })
    .unwrap();
}

#[test]
fn checking_permissions_leaves_the_tree_selection_and_expansion_untouched() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        let tree = open_trees(&view, w, cx)[2].clone();
        preview(&view, 2, w, cx);
        click(tree_point(&tree, 0, 38., cx), w, cx);
        redraw(w, cx);
        assert_eq!(view.read(cx).examples.trees.allowed, [true; 3]);
        assert_eq!(tree.read(cx).len(), 4);
        assert_eq!(tree.read(cx).selected_index(), None);
        click(tree_point(&tree, 1, 54., cx), w, cx);
        redraw(w, cx);
        assert_eq!(view.read(cx).examples.trees.allowed, [false, true, true]);
        assert_eq!(tree.read(cx).selected_index(), None);
        press("space", w, cx);
        assert_eq!(view.read(cx).examples.trees.allowed, [true; 3]);
        assert_eq!(tree.read(cx).len(), 4);
    })
    .unwrap();
}

#[test]
fn tree_context_menu_keeps_the_original_selection_and_restores_focus() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    let tree = app
        .update_window(handle, |_, w, cx| {
            let tree = open_trees(&view, w, cx)[4].clone();
            preview(&view, 4, w, cx);
            click(tree_point(&tree, 1, 78., cx), w, cx);
            redraw(w, cx);
            assert_eq!(tree.read(cx).len(), 4);
            assert_eq!(tree.read(cx).selected_index(), Some(1));
            click_with(MouseButton::Right, tree_point(&tree, 0, 78., cx), w, cx);
            redraw(w, cx);
            assert_eq!(tree.read(cx).selected_index(), Some(1));
            assert!(treen::menu::context_menus(w, cx).is_some());
            press("escape", w, cx);
            tree
        })
        .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert!(treen::menu::context_menus(w, cx).is_none());
        press("shift-f10", w, cx);
        assert!(treen::menu::context_menus(w, cx).is_some());
        press("escape", w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        click(tree_point(&tree, 1, 30., cx), w, cx);
        redraw(w, cx);
        assert_eq!(tree.read(cx).len(), 2);
        assert_eq!(tree.read(cx).selected_index(), Some(1));
    })
    .unwrap();
}

#[test]
fn replacing_examples_during_device_loading_releases_the_old_tree() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    let (old, current) = app
        .update_window(handle, |_, w, cx| {
            let old = open_trees(&view, w, cx)[5].downgrade();
            // Changing the gallery language replaces the examples while a load can be pending.
            view.update(cx, |gallery, _| gallery.examples = crate::pages::Examples::new());
            let current = open_trees(&view, w, cx)[5].clone();
            assert!(current.read(cx).is_empty());
            (old, current)
        })
        .unwrap();
    app.run_until_parked();
    assert!(old.upgrade().is_none());
    app.update(|cx| assert_eq!(current.read(cx).index_of(&"DV-10000".into()), Some(10_000)));
}

#[test]
fn the_virtual_tree_reaches_its_last_record_without_scrolling_the_page() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    let tree = app
        .update_window(handle, |_, w, cx| {
            assert!(view.read(cx).examples.trees.states[5].get().is_none());
            let [expanded, _, _, _, _, tree] = open_trees(&view, w, cx);
            assert!(tree.read(cx).is_empty());
            assert_eq!(expanded.read(cx).len(), 4);
            tree
        })
        .unwrap();
    app.run_until_parked();
    app.update_window(handle, |_, w, cx| {
        assert_eq!(tree.read(cx).len(), 10_001);
        preview(&view, 5, w, cx);
        let outer_offset = view.read(cx).detail.offset();
        let scroll = tree.read(cx).scroll_handle().scroll();
        assert_eq!(scroll.max_offset().y + scroll.bounds().size.height, px(320_032.));
        click(tree_point(&tree, 1, 74., cx), w, cx);
        redraw(w, cx);
        press("end", w, cx);
        assert_eq!(tree.read(cx).selected_item().unwrap().id, "DV-10000");
        assert_eq!(scroll.offset().y, -scroll.max_offset().y);
        assert_eq!(view.read(cx).detail.offset(), outer_offset);
        press("home", w, cx);
        assert_eq!(scroll.offset().y, px(0.));
    })
    .unwrap();
}
