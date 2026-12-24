//! Exercise the same menu through both host overlays and the actual key bindings.

use gpui::{FocusHandle, MouseButton};

use super::*;
use crate::menu::ContextMenuExt;

struct Host {
    before: FocusHandle,
    trigger: FocusHandle,
    after: FocusHandle,
    hits: Rc<Cell<usize>>,
    context: bool,
    levels: usize,
}

impl Host {
    fn new(context: bool, levels: usize, cx: &mut Context<Self>) -> Self {
        Self {
            before: cx.focus_handle(),
            trigger: cx.focus_handle(),
            after: cx.focus_handle(),
            hits: Rc::default(),
            context,
            levels,
        }
    }
}

fn chain(menu: PopupMenu, levels: usize, hits: Rc<Cell<usize>>, trigger: FocusHandle) -> PopupMenu {
    if levels == 1 {
        return menu.item(PopupMenuItem::new("Run").on_click(move |_, window, _| {
            assert!(trigger.is_focused(window));
            hits.set(hits.get() + 1);
        }));
    }
    menu.item(PopupMenuSub::new(format!("Level {levels}"), move |menu, _, _| {
        chain(menu, levels - 1, hits.clone(), trigger.clone())
    }))
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hits = self.hits.clone();
        let trigger = self.trigger.clone();
        let levels = self.levels;
        let build =
            move |m, _: &mut Window, _: &mut Context<PopupMenu>| chain(m, levels, hits.clone(), trigger.clone());
        let button = Button::new("trigger").label("Actions").track_focus(&self.trigger);
        let menu = if self.context {
            div().context_menu(build).child(button).into_any_element()
        } else {
            button.dropdown_menu(build).into_any_element()
        };
        div()
            .size_full()
            .child(Button::new("before").label("Before").track_focus(&self.before))
            .child(menu)
            .child(Button::new("after").label("After").track_focus(&self.after))
            .children(context_menus(window, cx))
    }
}

#[test]
fn deep_menus_preserve_the_active_descendant_and_restore_focus_before_running_once() {
    // More levels than GPUI permits nested deferred draws.
    for context in [false, true] {
        exercise(context, 12, "enter");
    }
}

#[test]
fn replacing_a_context_menu_preserves_the_original_return_target() {
    let mut app = themed_app();
    app.update(|cx| cx.set_reduce_motion(true));
    let (host, cx) = app.add_window_view(|_, cx| Host::new(true, 2, cx));
    let trigger = cx.update(|window, cx| {
        let trigger = host.read(cx).trigger.clone();
        trigger.focus(window, cx);
        window.draw(cx).clear(cx);
        trigger
    });
    press(cx, "shift-f10");
    press(cx, "right");
    let second = cx.update(|window, cx| {
        assert!(!trigger.is_focused(window));
        let second = PopupMenu::build(window, cx, |m, _, _| m.item(PopupMenuItem::new("Second")));
        open_context_menu(Default::default(), second.clone(), window, cx);
        open_context_menu(point(px(80.), px(100.)), second.clone(), window, cx);
        window.draw(cx).clear(cx);
        assert!(second.read(cx).state().focus().is_focused(window));
        second
    });
    press(cx, "escape");
    cx.update(|window, cx| {
        assert!(trigger.is_focused(window));
        open_context_menu(Default::default(), second, window, cx);
        assert!(context_menus(window, cx).is_none());
        assert!(trigger.is_focused(window));
    });
}

#[test]
fn tab_closes_the_entire_chain_and_traverses_from_the_trigger() {
    for context in [false, true] {
        for key in ["tab", "shift-tab"] {
            exercise(context, 3, key);
        }
    }
}

fn exercise(context: bool, levels: usize, finish: &'static str) {
    let mut app = themed_app();
    app.update(|cx| cx.set_reduce_motion(true));
    let (host, cx) = app.add_window_view(|_, cx| Host::new(context, levels, cx));
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        host.read(cx).trigger.clone().focus(window, cx);
        window.draw(cx).clear(cx);
    });
    press(cx, if context { "shift-f10" } else { "down" });
    for remaining in (2..=levels).rev() {
        cx.update(|window, _| assert_active(window, &format!("Level {remaining}")));
        press(cx, "right");
    }
    cx.update(|window, _| {
        assert_active(window, "Run");
        let nodes = accessibility_nodes(window);
        let menus: Vec<_> = nodes.values().filter(|n| n["aria"]["role"] == "Menu").collect();
        assert_eq!(menus.len(), levels);
        assert!(menus.iter().any(|n| n["aria"]["label"] == "Level 2"));
    });
    press(cx, "escape");
    cx.update(|window, _| assert_active(window, "Level 2"));
    press(cx, "right");
    press(cx, finish);
    cx.update(|window, cx| {
        let state = host.read(cx);
        assert!(
            !accessibility_nodes(window)
                .values()
                .any(|n| n["aria"]["role"] == "Menu")
        );
        assert_eq!(state.hits.get(), usize::from(finish == "enter"));
        let expected = match finish {
            "tab" => &state.after,
            "shift-tab" => &state.before,
            _ => &state.trigger,
        };
        assert!(expected.is_focused(window), "context={context}, key={finish}");
    });
}

#[test]
fn dropdown_identity_follows_the_trigger() {
    let menu = |row: usize| Button::new(("actions", row)).dropdown_menu(|m, _, _| m).id;
    assert_ne!(menu(2), menu(52));
    assert_eq!(menu(52), menu(52));
}

#[test]
fn only_the_innermost_nonempty_context_menu_opens_and_restores_focus() {
    use crate::tests::{accessibility_nodes, press, themed_app};

    struct Host {
        sibling: FocusHandle,
        empty: bool,
    }
    impl Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let empty = self.empty;
            let child = div().size(px(80.)).context_menu(
                move |m, _, _| {
                    if empty { m } else { m.item(PopupMenuItem::new("Inner")) }
                },
            );
            div()
                .size_full()
                .child(
                    div()
                        .size(px(160.))
                        .context_menu(|m, _, _| m.item(PopupMenuItem::new("Outer")))
                        .child(child),
                )
                .child(div().id("sibling").track_focus(&self.sibling).size(px(36.)))
                .children(context_menus(window, cx))
        }
    }
    for (empty, expected) in [(false, "Inner"), (true, "Outer")] {
        let mut app = themed_app();
        app.update(|cx| cx.set_reduce_motion(true));
        let (host, cx) = app.add_window_view(|_, cx| Host {
            sibling: cx.focus_handle(),
            empty,
        });
        cx.simulate_accessibility_activation();
        let focus = cx.update(|w, cx| {
            let focus = host.read(cx).sibling.clone();
            focus.focus(w, cx);
            w.draw(cx).clear(cx);
            focus
        });
        let at = point(px(32.), px(32.));
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let items: Vec<_> = nodes
                .values()
                .filter(|n| n["aria"]["role"] == "MenuItem")
                .map(|n| &n["aria"]["label"])
                .collect();
            assert_eq!(items, [expected]);
        });
        press(cx, "escape");
        cx.update(|w, _| assert!(focus.is_focused(w)));
    }
}

#[test]
fn shift_f10_opens_at_the_focused_target_and_enter_runs_the_first_available_item() {
    use crate::tests::{press, themed_app};
    use std::cell::Cell;

    fn attach<T: ContextMenuExt>(target: T, calls: Rc<Cell<usize>>) -> T {
        target.context_menu(move |m, _, _| {
            let calls = calls.clone();
            m.item(PopupMenuItem::new("Unavailable").disabled(true)).item(
                PopupMenuItem::element(|_, _| div().size(px(12.)).debug_selector(|| "entry".into()))
                    .on_click(move |_, _, _| calls.set(calls.get() + 1)),
            )
        })
    }

    struct Host(FocusHandle, Rc<Cell<usize>>);
    impl Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(attach(div().size(px(64.)), self.1.clone()).child(div().id("child").track_focus(&self.0)))
                .children(context_menus(window, cx))
        }
    }
    let mut app = themed_app();
    app.update(|cx| cx.set_reduce_motion(true));
    let (view, cx) = app.add_window_view(|_, cx| Host(cx.focus_handle(), Rc::default()));
    cx.update(|w, cx| {
        let focus = view.read(cx).0.clone();
        focus.focus(w, cx);
        w.draw(cx).clear(cx);
    });
    press(cx, "shift-f10");
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert!(cx.debug_bounds("entry").is_some_and(|bounds| bounds.top() >= px(64.)));
    press(cx, "enter");
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).1.get(), 1);
        assert!(view.read(cx).0.is_focused(w));
    });
}
