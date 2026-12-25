use std::{cell::Cell, rc::Rc, sync::Arc};

use gpui::{
    App, AppContext as _, Context, FocusHandle, HeadlessAppContext, InteractiveElement as _, IntoElement, KeyBinding,
    NoAction, NoopTextSystem, ParentElement as _, Render, Window, div, px, size,
};
use treen_theme::{ActiveTheme as _, ThemeAppearance, ThemeConfig};

use crate::{Button, init};

fn app() -> HeadlessAppContext {
    HeadlessAppContext::new(Arc::new(NoopTextSystem::new()))
}

fn binding_count(cx: &App) -> usize {
    cx.key_bindings().borrow().bindings().len()
}

#[test]
fn theme_metrics_and_fonts_are_local_to_each_application() {
    let mut first = app();
    let mut second = app();
    let check = |cx: &App, gap, radius, height, mono: &str| {
        let theme = cx.theme();
        assert_eq!(theme.space().s8, px(gap));
        assert_eq!(theme.radius().r8, px(radius));
        assert_eq!(crate::Size::Medium.control_height(theme), px(height));
        assert_eq!(theme.font().mono.as_ref(), mono);
    };
    let install = |cx: &mut App, gap, radius, height, mono: &'static str| {
        let mut config = ThemeConfig::default();
        config.tokens.spacing.s8 = px(gap);
        config.tokens.radius.r8 = px(radius);
        config.tokens.control.md.height = px(height);
        config.tokens.font.mono = mono.into();
        config.resolve().unwrap().install(cx);
    };
    first.update(|cx| {
        assert!(!cx.has_global::<treen_theme::Theme>());
        assert_eq!(cx.theme().space().s8, px(8.));
        assert!(!cx.has_global::<treen_theme::Theme>());
        install(cx, 9., 7., 36., "Mono A");
    });
    second.update(|cx| {
        assert_eq!(cx.theme().controls().md.height, px(32.));
        install(cx, 11., 3., 42., "Mono B");
    });
    first.update(|cx| {
        check(cx, 9., 7., 36., "Mono A");
        treen_theme::init(cx);
        assert_eq!(cx.theme().controls().md.height, px(32.));
    });
    second.update(|cx| check(cx, 11., 3., 42., "Mono B"));
}

#[test]
fn the_window_builder_initializes_the_app_before_constructing_content() {
    let mut app = app();
    let original = app.update(|cx| binding_count(cx));
    let builder = init(move |window, cx| {
        assert!(!cx.theme().is_dark());
        assert!(binding_count(cx) > original);
        Page::new(window, cx)
    });
    app.update(|cx| {
        assert!(!cx.has_global::<treen_theme::Theme>());
        assert_eq!(binding_count(cx), original);
    });
    let handle: crate::WindowHandle<Page> = app.open_window(size(px(480.), px(180.)), builder).unwrap();
    let view = app.update(|cx| handle.read(cx).unwrap().content().clone());
    app.update_window(handle.into(), |_, window, cx| {
        enter_window("tab", window, cx);
        assert!(view.read(cx).first.is_focused(window));
    })
    .unwrap();
}

#[test]
fn shortcuts_follow_the_app_keymap_across_opening_and_resetting_windows() {
    let bounds = size(px(480.), px(180.));
    let mut first = app();
    let before = first.update(|cx| binding_count(cx));
    first.open_window(bounds, init(Page::new)).unwrap();
    let count = first.update(|cx| binding_count(cx));
    assert!(count > before);
    first.open_window(bounds, init(Page::new)).unwrap();
    first.update(|cx| {
        assert_eq!(binding_count(cx), count);
        cx.clear_key_bindings();
    });
    first.open_window(bounds, init(Page::new)).unwrap();
    first.update(|cx| assert_eq!(binding_count(cx), count - before));

    let mut second = app();
    second.open_window(bounds, init(Page::new)).unwrap();
    second.update(|cx| assert_eq!(binding_count(cx), count));
}

#[test]
fn opening_another_window_keeps_host_overrides_in_place() {
    let mut app = app();
    let bounds = size(px(480.), px(180.));
    app.open_window(bounds, init(Page::new)).unwrap();
    let version = app.update(|cx| {
        cx.bind_keys([KeyBinding::new("tab", NoAction, Some(super::CONTEXT))]);
        cx.key_bindings().borrow().version()
    });
    app.open_window(bounds, init(Page::new)).unwrap();
    app.update(|cx| assert!(cx.key_bindings().borrow().version() == version));
}

#[test]
fn rebuilding_after_a_reset_keeps_targeted_host_unbindings() {
    use crate::menu::ShowContextMenu;
    use gpui::{Action as _, Unbind};

    let mut app = app();
    let bounds = size(px(480.), px(180.));
    app.open_window(bounds, init(Page::new)).unwrap();
    app.update(|cx| {
        assert_eq!(
            cx.key_bindings().borrow().bindings_for_action(&ShowContextMenu).count(),
            1
        );
        cx.clear_key_bindings();
        cx.bind_keys([KeyBinding::new(
            "shift-f10",
            Unbind(ShowContextMenu.name().into()),
            None,
        )]);
    });
    app.open_window(bounds, init(Page::new)).unwrap();
    app.update(|cx| {
        let keymap = cx.key_bindings();
        let map = keymap.borrow();
        assert_eq!(map.bindings_for_action(&ShowContextMenu).count(), 0);
        assert_eq!(map.bindings().filter(|b| b.action().as_any().is::<Unbind>()).count(), 1);
    });
}

#[test]
fn disabling_tab_before_the_first_window_keeps_focus_on_save() {
    for scope in [Some(super::CONTEXT), None] {
        let mut app = app();
        app.update(|cx| cx.bind_keys([KeyBinding::new("tab", NoAction, scope)]));
        let window = app.open_window(size(px(480.), px(180.)), init(Page::new)).unwrap();
        let page = window.read_with(&app, |root, _| root.content().clone()).unwrap();
        app.update_window(window.into(), |_, w, cx| {
            let save = page.read(cx).first.clone();
            save.focus(w, cx);
            press("tab", w, cx);
            assert!(save.is_focused(w), "Tab was disabled in {scope:?}");
            page.read(cx).last.clone().focus(w, cx);
            press("shift-tab", w, cx);
            assert!(save.is_focused(w));
            enter_window("tab", w, cx);
            assert!(w.focused(cx).is_none());
        })
        .unwrap();
    }
}

#[test]
fn a_window_override_leaves_dialog_traversal_alone_but_a_global_override_stops_it() {
    let mut app = app();
    app.update(|cx| cx.bind_keys([KeyBinding::new("tab", NoAction, Some(super::CONTEXT))]));
    let window = app.open_window(size(px(640.), px(480.)), init(Page::new)).unwrap();
    app.update_window(window.into(), |_, w, cx| {
        let save = cx.focus_handle();
        let cancel = cx.focus_handle();
        let buttons = (save.clone(), cancel.clone());
        crate::open_dialog(w, cx, move |dialog, _, _| {
            dialog
                .close_button(false)
                .child(Button::new("save").label("Save").track_focus(&buttons.0))
                .child(Button::new("cancel").label("Cancel").track_focus(&buttons.1))
        });
        w.draw(cx).clear(cx);
        save.focus(w, cx);
        press("tab", w, cx);
        assert!(cancel.is_focused(w));
        cx.bind_keys([KeyBinding::new("tab", NoAction, None)]);
        press("tab", w, cx);
        assert!(cancel.is_focused(w));
    })
    .unwrap();
}

#[test]
fn initial_traversal_honors_the_current_keymap_and_ignores_unrelated_contexts() {
    let mut app = app();
    app.update(|cx| cx.bind_keys([KeyBinding::new("tab", NoAction, Some("OtherWindow"))]));
    let window = app.open_window(size(px(480.), px(180.)), init(Page::new)).unwrap();
    let page = window.read_with(&app, |root, _| root.content().clone()).unwrap();
    app.update_window(window.into(), |_, w, cx| {
        enter_window("tab", w, cx);
        assert!(page.read(cx).first.is_focused(w));
        cx.bind_keys([KeyBinding::new("tab", NoAction, Some(super::CONTEXT))]);
        enter_window("tab", w, cx);
        assert!(w.focused(cx).is_none());
        enter_window("shift-tab", w, cx);
        assert!(page.read(cx).last.is_focused(w));
        cx.bind_keys([KeyBinding::new("shift-tab", NoAction, None)]);
        enter_window("shift-tab", w, cx);
        assert!(w.focused(cx).is_none());
    })
    .unwrap();
}

gpui::actions!(treen_tests, [HostTab]);

#[test]
fn a_remapped_tab_runs_the_host_action_once_and_preserves_host_rule_order() {
    let mut app = app();
    let calls = Rc::new(Cell::new(0));
    app.update(|cx| {
        let calls = calls.clone();
        cx.on_action(move |_: &HostTab, _| calls.set(calls.get() + 1));
        cx.bind_keys([
            KeyBinding::new("tab", NoAction, Some(super::CONTEXT)),
            KeyBinding::new("tab", HostTab, Some(super::CONTEXT)),
        ]);
    });
    let window = app.open_window(size(px(480.), px(180.)), init(Page::new)).unwrap();
    let page = window.read_with(&app, |root, _| root.content().clone()).unwrap();
    app.update_window(window.into(), |_, w, cx| {
        let save = page.read(cx).first.clone();
        save.focus(w, cx);
        press("tab", w, cx);
        assert_eq!(calls.get(), 1);
        assert!(save.is_focused(w));
    })
    .unwrap();
}

struct Page {
    first: FocusHandle,
    last: FocusHandle,
}

impl Page {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            first: cx.focus_handle(),
            last: cx.focus_handle(),
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(Button::new("save").label("Save").track_focus(&self.first))
            .child(Button::new("cancel").label("Cancel").track_focus(&self.last))
    }
}

fn enter_window(key: &str, window: &mut Window, cx: &mut App) {
    window.blur(cx);
    press(key, window, cx);
}

fn press(key: &str, window: &mut Window, cx: &mut App) {
    window.refresh();
    window.draw(cx).clear(cx);
    crate::tests::dispatch_key(key, window, cx);
}

#[test]
fn new_windows_preserve_the_host_theme_and_keep_focus_and_overlays_local() {
    let mut app = app();
    app.update(|cx| {
        ThemeConfig::for_mode(ThemeAppearance::Dark)
            .resolve()
            .unwrap()
            .install(cx);
    });
    let size = size(px(600.), px(400.));
    let first = app.open_window(size, init(Page::new)).unwrap();
    let count = app.update(|cx| binding_count(cx));
    let second = app.open_window(size, init(Page::new)).unwrap();
    let first_root = first.entity(&app).unwrap().downgrade();
    let page = first.read_with(&app, |root, _| root.content().clone()).unwrap();
    let notifications = app
        .update_window(first.into(), |_, window, cx| {
            assert!(cx.theme().is_dark());
            assert_eq!(binding_count(cx), count);
            enter_window("tab", window, cx);
            assert!(page.read(cx).first.is_focused(window));
            crate::open_dialog(window, cx, |dialog, _, _| {
                dialog
                    .close_button(false)
                    .child(Button::new("confirm").label("Confirm"))
            });
            enter_window("shift-tab", window, cx);
            assert!(
                crate::overlay::focus_scope(window, cx)
                    .unwrap()
                    .contains_focused(window, cx)
            );
            crate::push_notification(window, crate::Notification::info("Saved"), cx);
            crate::overlay::WindowLayers::get(window, cx)
                .unwrap()
                .toasts
                .as_ref()
                .unwrap()
                .downgrade()
        })
        .unwrap();

    let page = second.read_with(&app, |root, _| root.content().clone()).unwrap();
    app.update_window(second.into(), |_, window, cx| {
        assert!(!crate::has_dialog(window, cx));
        assert!(crate::notification_list(window, cx).is_none());
        enter_window("shift-tab", window, cx);
        assert!(page.read(cx).last.is_focused(window));
    })
    .unwrap();
    app.update_window(first.into(), |_, window, _| window.remove_window())
        .unwrap();
    app.run_until_parked();
    assert!(first_root.upgrade().is_none());
    assert!(notifications.upgrade().is_none());
    app.update_window(second.into(), |_, window, cx| {
        enter_window("tab", window, cx);
        assert!(page.read(cx).first.is_focused(window));
    })
    .unwrap();
}

#[test]
fn traversal_leaves_plain_windows_and_replaced_roots_alone() {
    let mut app = app();
    let size = size(px(480.), px(180.));
    let standard = app.open_window(size, init(Page::new)).unwrap();
    let retained = standard.entity(&app).unwrap();
    let plain = app
        .open_window(size, |window, cx| cx.new(|cx| Page::new(window, cx)))
        .unwrap();
    app.update_window(plain.into(), |_, window, cx| {
        enter_window("tab", window, cx);
        assert!(window.focused(cx).is_none());
    })
    .unwrap();
    app.update_window(standard.into(), |_, window, cx| {
        window.replace_root(cx, Page::new);
        enter_window("tab", window, cx);
        assert!(window.focused(cx).is_none());
    })
    .unwrap();
    drop(retained);
    app.run_until_parked();
    app.update_window(standard.into(), |_, window, cx| {
        enter_window("shift-tab", window, cx);
        assert!(window.focused(cx).is_none());
    })
    .unwrap();
}
