use crate::{TreeEvent, TreeItem, TreeState};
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
