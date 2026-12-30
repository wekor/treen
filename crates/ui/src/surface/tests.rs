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
fn prewarming_resolves_only_the_tabular_font_selected_by_the_host() {
    use gpui::{PlatformTextSystem as _, font};

    for (json, enabled) in [
        (None, true),
        (
            Some(r#"{"tokens":{"font":{"family":"Custom","features":{"tnum":1,"liga":0}}}}"#),
            true,
        ),
        (Some(r#"{"tokens":{"font":{"features":{"tnum":0}}}}"#), false),
        (Some(r#"{"tokens":{"font":{"features":{"liga":1}}}}"#), false),
    ] {
        let mut app = app();
        app.update(|cx| {
            if let Some(json) = json {
                treen_theme::apply(json, cx).unwrap();
            }
            super::prewarm_tabular_numbers(cx);
        });
        app.run_until_parked();
        app.update(|cx| {
            let theme = cx.theme().font();
            let mut expected = font(theme.family.clone());
            expected.weight = theme.body().weight;
            expected.features = crate::style::tabular_numbers(theme.features.clone());
            // Query the backend directly so the assertion cannot warm GPUI's cache.
            let id = NoopTextSystem::new().font_id(&expected).unwrap();
            assert_eq!(cx.text_system().get_font_for_id(id), enabled.then_some(expected));
        });
    }
}

#[test]
fn tabular_numbers_use_the_default_only_without_explicit_features() {
    use gpui::{FontFeatures, Styled as _, canvas};

    struct Sample(Rc<Cell<Option<FontFeatures>>>);
    impl Render for Sample {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let input = w.use_keyed_state("amount", cx, crate::InputState::new);
            let captured = self.0.clone();
            let probe = canvas(
                move |_, w, _| captured.set(Some(w.text_style().font_features)),
                |_, _, _, _| {},
            );
            crate::NumberInput::new(&input).suffix(probe.size(px(1.)))
        }
    }

    let mut app = app();
    let sample = Rc::new(Cell::new(None));
    let captured = sample.clone();
    let window = app
        .open_window(size(px(280.), px(60.)), init(move |_, _| Sample(captured)))
        .unwrap();
    for json in [
        "{}",
        r#"{"tokens":{"font":{"features":{"tnum":0}}}}"#,
        r#"{"tokens":{"font":{"features":{"tnum":1,"liga":0}}}}"#,
    ] {
        app.update_window(window.into(), |_, w, cx| {
            let theme = ThemeConfig::from_json(json).unwrap().resolve().unwrap();
            theme.install(cx);
            w.refresh();
            w.draw(cx).clear(cx);
            let actual = sample.take().expect("numeric control rendered");
            if json == "{}" {
                assert_eq!(actual.tag_value_list(), &[("tnum".to_owned(), 1)]);
            } else {
                assert_eq!(actual, cx.theme().font().features);
            }
        })
        .unwrap();
    }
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
fn window_units_follow_the_theme_during_construction_and_after_a_theme_change() {
    let mut app = app();
    let set_size = |cx: &mut App, size| {
        let mut config = ThemeConfig::default();
        config.tokens.font.size = px(size);
        config.resolve().unwrap().install(cx);
    };
    app.update(|cx| set_size(cx, 18.));
    let open = |app: &mut HeadlessAppContext, expected| {
        app.open_window(
            size(px(480.), px(180.)),
            init(move |w, cx| {
                assert_eq!(w.rem_size(), px(expected));
                Page::new(w, cx)
            }),
        )
        .unwrap()
    };
    let first = open(&mut app, 18.);
    app.update(|cx| set_size(cx, 14.));
    let second = open(&mut app, 14.);
    for window in [first, second] {
        app.update_window(window.into(), |_, w, cx| {
            w.draw(cx).clear(cx);
            assert_eq!(w.rem_size(), px(14.));
        })
        .unwrap();
    }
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
fn base_and_window_defaults_can_be_installed_in_either_order() {
    use treen_base::input::ClipboardAction;

    for base_first in [true, false] {
        let mut app = app();
        for _ in 0..2 {
            if base_first {
                app.update(treen_base::bind_keys);
            }
            app.open_window(size(px(480.), px(180.)), init(Page::new)).unwrap();
            app.update(|cx| {
                let count = binding_count(cx);
                treen_base::bind_keys(cx);
                assert_eq!(
                    cx.key_bindings()
                        .borrow()
                        .bindings_for_action(&ClipboardAction::Copy)
                        .count(),
                    1
                );
                assert_eq!(binding_count(cx), count);
                cx.clear_key_bindings();
            });
        }
    }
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
fn dismissing_the_last_notification_returns_to_the_control_that_entered_the_stack() {
    for reduced in [true, false] {
        let mut app = app();
        let window = app.open_window(size(px(620.), px(360.)), init(Page::new)).unwrap();
        let page = window.read_with(&app, |root, _| root.content().clone()).unwrap();
        app.update_window(window.into(), |_, w, cx| {
            cx.set_reduce_motion(reduced);
            let first = page.read(cx).first.clone();
            let last = page.read(cx).last.clone();
            first.focus(w, cx);
            crate::push_notification(w, crate::Notification::info("Saved"), cx);
            press("tab", w, cx);
            assert!(last.is_focused(w));
            press("tab", w, cx);
            assert!(!first.is_focused(w) && !last.is_focused(w));
            press("escape", w, cx);
            assert!(last.is_focused(w));
        })
        .unwrap();
    }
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
                .first()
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
fn replacing_the_root_discards_its_modals_but_keeps_window_notifications() {
    struct Replacement;
    impl Render for Replacement {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .children(crate::modal_layers(w, cx))
                .children(crate::notification_list(w, cx))
        }
    }

    let mut app = app();
    let handle = app.open_window(size(px(600.), px(400.)), init(Page::new)).unwrap();
    let page = handle.read_with(&app, |root, _| root.content().clone()).unwrap();
    let weak = page.downgrade();
    let window = handle.into();
    app.update_window(window, |_, w, cx| {
        crate::open_dialog(w, cx, move |dialog, _, _| {
            let _page = &page;
            dialog.title("Old page")
        });
        crate::push_notification(w, crate::Notification::info("Saved"), cx);
        w.draw(cx).clear(cx);
        assert!(crate::has_dialog(w, cx));
        w.replace_root(cx, |_, _| Replacement);
        assert!(!crate::has_dialog(w, cx));
        w.draw(cx).clear(cx);
    })
    .unwrap();
    app.run_until_parked();
    assert!(weak.upgrade().is_none());
    app.update_window(window, |_, w, cx| {
        assert!(crate::notification_list(w, cx).is_some());
        crate::clear_overlays(w, cx);
        assert!(crate::notification_list(w, cx).is_none());
    })
    .unwrap();
}

#[test]
fn a_sheet_opened_during_construction_and_a_context_menu_belong_to_the_root() {
    use crate::menu::{PopupMenu, PopupMenuItem, context_menus, open_context_menu};

    let mut app = app();
    let handle = app
        .open_window(
            size(px(600.), px(400.)),
            init(|w, cx| {
                crate::open_sheet(w, cx, |sheet, _, _| sheet.title("Details"));
                Page::new(w, cx)
            }),
        )
        .unwrap();
    let retained = handle.entity(&app).unwrap();
    app.update_window(handle.into(), |_, w, cx| {
        assert!(crate::overlay::active_sheet(w, cx).is_some());
        let menu = PopupMenu::build(w, cx, |menu, _, _| menu.item(PopupMenuItem::new("Copy")));
        open_context_menu(Default::default(), menu, w, cx);
        assert!(context_menus(w, cx).is_some());
        w.replace_root(cx, Page::new);
        assert!(crate::overlay::active_sheet(w, cx).is_none());
        assert!(context_menus(w, cx).is_none());
    })
    .unwrap();
    drop(retained);
}

#[test]
fn releasing_an_old_root_cannot_close_a_new_dialog_or_run_old_callbacks() {
    let mut app = app();
    let handle = app.open_window(size(px(600.), px(400.)), init(Page::new)).unwrap();
    let retained = handle.entity(&app).unwrap();
    let window = handle.into();
    app.update_window(window, |_, w, cx| {
        crate::Overlay::dialog(|d, _, _| d)
            .on_close(|_, _| panic!("old callback ran after root replacement"))
            .open(w, cx)
            .close(w, cx);
        w.replace_root(cx, Page::new);
    })
    .unwrap();
    app.run_until_parked();
    app.update_window(window, |_, w, cx| {
        crate::open_dialog(w, cx, |dialog, _, _| dialog.title("New page"));
    })
    .unwrap();
    drop(retained);
    app.run_until_parked();
    app.update_window(window, |_, w, cx| assert!(crate::has_dialog(w, cx)))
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
