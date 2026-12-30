use crate::{TreeEvent, TreeItem, TreeModel, TreeState};
use gpui::{AppContext, ScrollStrategy, SharedString, TestAppContext};
use std::{cell::RefCell, rc::Rc};

fn node(id: &'static str) -> TreeItem {
    TreeItem::new(id, id)
}

fn visible(tree: &TreeState) -> Vec<(&str, usize)> {
    (0..tree.len())
        .map(|i| {
            let entry = tree.entry(i).unwrap();
            (entry.item().id.as_ref(), entry.depth())
        })
        .collect()
}

#[test]
fn prepared_models_move_across_threads_and_replace_rows_without_resetting_focus() {
    let (initial, replacement) = std::thread::spawn(|| {
        let initial = TreeModel::new(vec![node("old")]);
        let replacement = TreeModel::new(vec![node("parent").child(node("child")), node("last")]);
        (initial, replacement)
    })
    .join()
    .unwrap();
    let app = TestAppContext::single();
    app.update(|cx| {
        let tree = cx.new(|cx| TreeState::from_model(initial, cx));
        tree.update(cx, |s, cx| {
            let focus = s.focus.clone();
            s.set_selected_id(Some(&"old".into()), cx);
            assert_eq!(s.selected_index(), Some(0));
            s.set_model(replacement, cx);
            assert_eq!(s.focus, focus);
            assert_eq!(s.selected_index(), None);
            assert_eq!(s.index_of(&"old".into()), None);
            assert!(s.actionable_entry(0, &"old".into()).is_none());
            assert_eq!(visible(s), [("parent", 0), ("last", 0)]);
            s.reveal_item(&"child".into(), ScrollStrategy::Nearest, cx);
            assert_eq!(visible(s), [("parent", 0), ("child", 1), ("last", 0)]);
            assert_eq!(s.index_of(&"child".into()), Some(1));
            assert_eq!(s.index_of(&"last".into()), Some(2));
        });
    });
}

#[test]
fn stale_and_disabled_rows_reject_actions() {
    TestAppContext::single().update(|cx| {
        let tree = TreeState::new(cx).items(vec![node("b"), node("c").disabled(true)]);
        assert!(tree.actionable_entry(0, &"a".into()).is_none());
        assert!(tree.actionable_entry(0, &"b".into()).is_some());
        assert!(tree.actionable_entry(1, &"c".into()).is_none());
        assert!(tree.actionable_entry(2, &"d".into()).is_none());
    });
}

#[test]
fn revealing_a_later_branch_keeps_other_branches_and_selection_by_id() {
    let app = TestAppContext::single();
    let events = Rc::new(RefCell::new(Vec::new()));
    let tree = app.update(|cx| {
        let tree = cx.new(|cx| {
            TreeState::new(cx).items(vec![
                node("A").expanded(true).child(node("a")),
                node("B").children([node("b"), node("C").child(node("c"))]),
                node("D"),
            ])
        });
        let log = events.clone();
        cx.subscribe(&tree, move |_, event: &TreeEvent, _| {
            log.borrow_mut().push(event.clone())
        })
        .detach();
        tree
    });
    app.update(|cx| {
        tree.update(cx, |s, cx| {
            assert_eq!(visible(s), [("A", 0), ("a", 1), ("B", 0), ("D", 0)]);
            s.set_selected_index(Some(3), cx);
            s.reveal_item(&"c".into(), ScrollStrategy::Nearest, cx);
            assert_eq!(
                visible(s),
                [("A", 0), ("a", 1), ("B", 0), ("b", 1), ("C", 1), ("c", 2), ("D", 0)]
            );
            assert_eq!(s.selected_index(), Some(6));
            s.set_expanded(2, true, cx);
            s.set_expanded(2, false, cx);
            assert_eq!(s.selected_item().unwrap().id, "D");
            assert_eq!(s.index_of(&"c".into()), None);
            s.set_selected_item(Some(&node("c")), cx);
            assert_eq!(s.selected_index(), Some(5));
            s.set_items(vec![node("C")], cx);
            assert!(s.selected_entry().is_none());
        })
    });
    assert_eq!(
        *events.borrow(),
        [
            TreeEvent::Expanded("B".into()),
            TreeEvent::Expanded("C".into()),
            TreeEvent::Collapsed("B".into()),
            TreeEvent::Expanded("B".into()),
        ]
    );
}

#[test]
fn a_hidden_selection_returns_when_the_same_branch_reopens() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let tree = cx.new(|cx| TreeState::new(cx).items(vec![node("parent").child(node("child")), node("sibling")]));
        tree.update(cx, |s, cx| {
            s.set_selected_id(Some(&"child".into()), cx);
            assert_eq!(s.selected_index(), None);
            assert_eq!(s.active_index(), Some(0));
            s.set_expanded(0, true, cx);
            assert_eq!(s.selected_item().unwrap().id, "child");
            assert_eq!(s.active_index(), Some(1));
            s.set_expanded(0, false, cx);
            assert_eq!(s.selected_index(), None);
            s.set_expanded(0, true, cx);
            assert_eq!(s.selected_index(), Some(1));
            s.set_selected_index(Some(usize::MAX), cx);
            assert_eq!(s.selected_index(), None);
            assert_eq!(s.active_index(), None);
        });
    });
}

#[test]
fn disabled_folders_block_reveal_without_partial_expansion_and_empty_folders_can_open() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let tree = cx.new(|cx| {
            TreeState::new(cx).items(vec![
                node("empty").folder(true),
                node("parent").child(node("disabled").disabled(true).child(node("child"))),
                node("end"),
            ])
        });
        tree.update(cx, |s, cx| {
            s.reveal_item(&"child".into(), ScrollStrategy::Nearest, cx);
            s.reveal_item(&"unknown".into(), ScrollStrategy::Nearest, cx);
            assert_eq!(s.len(), 3);
            assert!(!s.entry(1).unwrap().is_expanded());
            s.set_expanded(0, true, cx);
            assert!(s.entry(0).unwrap().is_expanded());
            assert_eq!(s.len(), 3);
            s.set_expanded(1, true, cx);
            s.set_expanded(2, true, cx);
            s.set_selected_index(Some(2), cx);
            assert_eq!(s.selected_index(), None);
            assert_eq!(s.len(), 4);
        });
    });
}

#[test]
fn collapsed_roots_keep_descendants_indexed_without_reserving_visible_rows_for_them() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let tree = cx.new(|cx| {
            TreeState::new(cx).items(vec![
                node("closed").child(
                    node("branch")
                        .expanded(true)
                        .children((0..1000).map(|i| TreeItem::new(i.to_string(), "hidden"))),
                ),
                node("shown").expanded(true).child(node("leaf")),
            ])
        });
        tree.update(cx, |s, cx| {
            assert_eq!(visible(s), [("closed", 0), ("shown", 0), ("leaf", 1)]);
            assert!(s.rows.visible.capacity() < 1000);
            let last = "999".into();
            s.reveal_item(&last, ScrollStrategy::Nearest, cx);
            assert_eq!(s.index_of(&last), Some(1001));
            assert_eq!(s.entry(1001).unwrap().depth(), 2);
            assert_eq!(s.index_of(&"leaf".into()), Some(1003));
        });
    });
}

#[test]
fn id_lookups_match_independently_allocated_paths_after_rows_shift() {
    TestAppContext::single().update(|cx| {
        let count = 512;
        let path = |i| SharedString::from(format!("workspace/projects/{i}/src/lib.rs"));
        let tree = cx.new(|cx| {
            TreeState::new(cx).items(vec![
                node("folder").child(node("child")),
                node("files")
                    .expanded(true)
                    .children((0..count).map(|i| TreeItem::new(path(i), "lib.rs"))),
            ])
        });
        tree.update(cx, |s, cx| {
            assert_eq!(s.index_of(&path(0)), Some(2));
            s.set_expanded(0, true, cx);
            for i in 0..count {
                assert_eq!(s.index_of(&path(i)), Some(i + 3));
            }
            assert_eq!(s.index_of(&path(count)), None);
        });
    });
}

#[test]
fn replacing_items_rebuilds_the_id_index_for_visible_and_hidden_nodes() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let tree = cx.new(|cx| TreeState::new(cx).items(vec![node("file"), node("removed")]));
        tree.update(cx, |s, cx| {
            let file = SharedString::from("file");
            assert_eq!(s.index_of(&file), Some(0));
            s.set_items(vec![node("folder").child(node("file")), node("last")], cx);
            assert_eq!(s.index_of(&"removed".into()), None);
            assert_eq!(s.index_of(&file), None);
            s.reveal_item(&file, ScrollStrategy::Nearest, cx);
            assert_eq!(s.index_of(&file), Some(1));
            assert_eq!(s.index_of(&"last".into()), Some(2));
        });
    });
}

#[test]
fn refresh_reuses_rows_without_keeping_stale_selection_or_oversized_buffers() {
    TestAppContext::single().update(|cx| {
        let forest = |prefix: &str, expanded| {
            vec![
                node("root")
                    .expanded(expanded)
                    .children((0..512).map(|i| TreeItem::new(format!("{prefix}-{i}"), "leaf"))),
            ]
        };
        let tree = cx.new(|cx| TreeState::new(cx).items(forest("old", true)));
        tree.update(cx, |s, cx| {
            let focus = s.focus.clone();
            let rows = s.rows.visible.as_ptr();
            s.set_selected_index(Some(512), cx);
            s.set_items(forest("new", true), cx);
            assert_eq!(s.rows.visible.as_ptr(), rows);
            assert_eq!(s.focus, focus);
            assert_eq!(s.active_index(), None);
            assert_eq!(s.index_of(&"old-511".into()), None);
            assert_eq!(s.index_of(&"new-511".into()), Some(512));

            s.set_items(forest("folded", false), cx);
            assert_eq!(s.len(), 1);
            assert!(s.rows.visible.capacity() < 512);
            s.reveal_item(&"folded-511".into(), ScrollStrategy::Nearest, cx);
            assert_eq!(s.index_of(&"folded-511".into()), Some(512));
            s.set_items(vec![node("only")], cx);
            assert_eq!(s.index_of(&"folded-511".into()), None);
            assert_eq!(visible(s), [("only", 0)]);
            s.set_items(Vec::new(), cx);
            assert_eq!(s.rows.visible.capacity(), 0);
            assert_eq!(s.index_of(&"only".into()), None);
            s.set_items(forest("again", true), cx);
            assert_eq!(s.index_of(&"again-511".into()), Some(512));
        });
    });
}

#[test]
fn appended_groups_keep_subtree_boundaries_and_sibling_metadata() {
    TestAppContext::single().update(|cx| {
        let branch = node("group")
            .children([])
            .child(node("first"))
            .children([node("nested").child(node("leaf")).expanded(true)])
            .children([])
            .child(node("last"));
        let tree = cx.new(|cx| TreeState::new(cx).items(vec![node("start").children([]), branch, node("end")]));
        tree.update(cx, |s, cx| {
            assert!(!s.entry(0).unwrap().is_folder());
            assert_eq!(visible(s), [("start", 0), ("group", 0), ("end", 0)]);
            s.set_expanded(1, true, cx);
            assert_eq!(s.index_of(&"leaf".into()), Some(4));
            let last = s.entry(5).unwrap();
            assert_eq!((last.depth(), last.position, last.siblings), (1, 3, 3));
            assert_eq!(s.rows.enabled_parent(4), Some(3));
            assert_eq!(s.rows.enabled_parent(3), Some(1));
            assert_eq!(s.rows.enabled_parent(1), None);
            s.set_expanded(1, false, cx);
            assert_eq!(s.index_of(&"end".into()), Some(2));
            s.reveal_item(&"leaf".into(), ScrollStrategy::Nearest, cx);
            assert_eq!(s.index_of(&"end".into()), Some(6));
        });
    });
}

#[test]
fn deep_import_and_reveal_are_iterative_and_do_not_copy_the_subtree() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let branch = (0..4096).rev().fold(node("target"), |child, i| {
            let id: SharedString = i.to_string().into();
            TreeItem::new(id.clone(), id).child(child)
        });
        let tree = cx.new(|cx| TreeState::new(cx).items(vec![branch]));
        tree.update(cx, |s, cx| {
            assert_eq!(s.len(), 1);
            s.reveal_item(&"target".into(), ScrollStrategy::Nearest, cx);
            assert_eq!(s.len(), 4097);
            assert_eq!(s.entry(4096).unwrap().depth(), 4096);
            s.set_expanded(0, false, cx);
            assert_eq!(s.len(), 1);
        });
    });
}
