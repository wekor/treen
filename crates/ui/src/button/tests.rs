use super::{Button, ButtonColors, ButtonVariant, ButtonVariants as _, LinkColor};
use crate::{ActiveTheme as _, tests::themed_app};
use gpui::{
    Context, FocusHandle, HeadlessAppContext, InputEvent as _, InteractiveElement, IntoElement, KeyUpEvent, Keystroke,
    NoopTextSystem, ParentElement, Render, StatefulInteractiveElement, Styled, Window, div, px, size,
};
use std::sync::Arc;
use treen_theme::StatusColor;

#[test]
fn the_ring_follows_keyboard_focus_and_disappears_on_pointer_input() {
    use crate::tests::dispatch_key;
    use gpui::{App, point};

    struct Actions;
    impl Render for Actions {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .child(Button::new("save").label("Save").tooltip("Save changes"))
                .child(Button::new("skip").label("Disabled").disabled(true))
                .child(Button::new("delete").destructive().label("Delete"))
        }
    }

    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    let window = app
        .open_window(size(px(480.), px(160.)), crate::init(|_, _| Actions))
        .unwrap();
    app.update_window(window.into(), |_, w, cx| {
        let edges = [cx.theme().ring, cx.theme().destructive.opacity(0.4)];
        let rings = |w: &mut Window, cx: &mut App| {
            w.draw(cx).clear(cx);
            let quads = w.painted_quads();
            edges.map(|color| quads.iter().any(|q| q.border_color == color))
        };
        w.blur(cx);
        assert_eq!(rings(w, cx), [false, false]);
        dispatch_key("tab", w, cx);
        assert_eq!(rings(w, cx), [true, false]);
        dispatch_key("tab", w, cx);
        assert_eq!(rings(w, cx), [false, true]);
        w.simulate_mouse_move(point(px(400.), px(100.)), cx);
        assert_eq!(rings(w, cx), [false, false]);
        dispatch_key("shift-tab", w, cx);
        assert_eq!(rings(w, cx), [true, false]);
    })
    .unwrap();
}

#[test]
fn copy_confirmation_updates_the_accessible_button_name() {
    use crate::tests::{accessibility_nodes, press};
    struct Copy;
    impl Render for Copy {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Button::copy("copy", "example")
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Copy);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        assert!(
            accessibility_nodes(w)
                .values()
                .any(|n| n["aria"]["label"] == crate::tr("common.copy"))
        );
    });
    // Open the hint before the label changes.
    press(cx, "right");
    press(cx, "enter");
    cx.update(|w, _| {
        let nodes = accessibility_nodes(w);
        for role in ["Button", "Tooltip"] {
            let hint = nodes.values().find(|n| n["aria"]["role"] == role).expect(role);
            assert_eq!(hint["aria"]["label"], crate::tr("common.copied"), "{role}");
        }
    });
    cx.run_until_parked();
    cx.executor().advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        let button = nodes.values().find(|n| n["aria"]["role"] == "Button").unwrap();
        assert_eq!(button["aria"]["label"], crate::tr("common.copy"));
    });
}

#[test]
fn primary_and_ghost_follow_the_active_theme_in_each_state() {
    let app = themed_app();
    app.update(|cx| {
        let primary = Button::new("save").primary();
        let mut config = treen_theme::ThemeConfig::default();
        config.colors.primary = config.colors.success;
        config.resolve().unwrap().install(cx);

        let theme = cx.theme();
        let colors = primary.palette(cx);
        assert_eq!(colors.rest.bg, theme.success);
        assert_eq!(colors.hovered.bg, theme.primary.opacity(0.8));
        assert_eq!(colors.pressed.bg, theme.primary.opacity(0.8));
        assert_eq!(colors.selected.bg, theme.primary.opacity(0.8));

        let ghost = Button::new("more").ghost().palette(cx);
        assert_eq!(ghost.rest.bg, gpui::transparent_black());
        assert_eq!(ghost.hovered.bg, theme.muted);
        assert_eq!(ghost.pressed.bg, ghost.hovered.bg);
        assert_eq!(ghost.selected.bg, ghost.hovered.bg);
    });
}

#[test]
fn base_nova_variants_follow_the_active_appearance() {
    let app = themed_app();
    app.update(|cx| {
        let destructive = Button::new("remove").destructive();
        for mode in [treen_theme::ThemeAppearance::Light, treen_theme::ThemeAppearance::Dark] {
            treen_theme::ThemeConfig::for_mode(mode).resolve().unwrap().install(cx);
            let t = cx.theme();
            let default = Button::new("default").palette(cx);
            assert_eq!(default.rest.bg, t.primary);
            assert_eq!(default.rest.fg, t.primary_foreground);
            assert_eq!(default.rest.border, gpui::transparent_black());
            assert_eq!(default.hovered.bg, t.primary.opacity(0.8));

            let outline = Button::new("outline").outline().palette(cx);
            assert_eq!(outline.rest.fg, t.foreground);
            assert_eq!(outline.rest.border, if t.is_dark() { t.input } else { t.border });
            assert_eq!(
                outline.rest.bg,
                if t.is_dark() {
                    t.input.opacity(0.3)
                } else {
                    t.background
                }
            );
            assert_eq!(
                outline.hovered.bg,
                if t.is_dark() { t.input.opacity(0.5) } else { t.muted }
            );

            let secondary = Button::new("secondary").secondary().palette(cx);
            assert_eq!(secondary.rest.bg, t.secondary);
            assert_eq!(secondary.rest.fg, t.secondary_foreground);
            assert_eq!(secondary.rest.border, gpui::transparent_black());
            assert_eq!(secondary.hovered.bg, t.secondary_hover());

            let palette = destructive.palette(cx);
            let (rest, hover) = if t.is_dark() { (0.2, 0.3) } else { (0.1, 0.2) };
            assert_eq!(palette.rest.bg, t.destructive.opacity(rest));
            assert_eq!(palette.hovered.bg, t.destructive.opacity(hover));
            assert_eq!(palette.pressed.bg, palette.hovered.bg);
            for look in [palette.rest, palette.hovered, palette.pressed, palette.selected] {
                assert_eq!(look.fg, t.destructive);
                assert_eq!(look.border, gpui::transparent_black());
            }

            let ghost = Button::new("ghost").ghost().palette(cx);
            assert_eq!(
                ghost.hovered.bg,
                if t.is_dark() { t.muted.opacity(0.5) } else { t.muted }
            );
            let link = Button::new("link").link().palette(cx);
            assert_eq!(link.rest.fg, t.primary);
            assert_eq!(link.rest.bg, gpui::transparent_black());
        }
    });
}

#[test]
fn destructive_foreground_applies_only_to_solid_buttons() {
    let app = themed_app();
    app.update(|cx| {
        let solid = Button::new("delete").filled(ButtonVariant::Destructive);
        let soft = Button::new("remove").destructive();
        let link = Button::new("unlink").link_color(LinkColor::Destructive);
        let mut config = treen_theme::ThemeConfig::default();
        config.colors.destructive = config.colors.success;
        config.colors.destructive_foreground = config.colors.muted;
        config.resolve().unwrap().install(cx);
        let t = cx.theme();
        let colors = solid.palette(cx);
        assert_eq!(t.destructive_foreground, t.muted);
        assert_eq!(colors.rest.bg, t.destructive);
        assert_eq!(colors.hovered.bg, t.status(StatusColor::Destructive).hover);
        assert_eq!(colors.pressed.bg, t.status(StatusColor::Destructive).active);
        for state in [colors.rest, colors.hovered, colors.pressed] {
            assert_eq!(state.fg, t.destructive_foreground);
        }
        assert_eq!(soft.palette(cx).rest.fg, t.status(StatusColor::Destructive).text);
        assert_eq!(link.palette(cx).rest.fg, t.status(StatusColor::Destructive).text);
    });
}

#[test]
fn named_host_colors_can_style_links_independently_of_primary() {
    let app = themed_app();
    app.update(|cx| {
        let mut config = treen_theme::ThemeConfig::default();
        let custom = config.colors.success;
        config.colors.insert("ball.run", custom);
        config.resolve().unwrap().install(cx);
        let ink = cx.theme().color("ball.run").unwrap();
        let link = Button::new("run").link_color(LinkColor::Custom(ink)).palette(cx);
        for state in [link.rest, link.hovered, link.pressed, link.selected] {
            assert_eq!(state.fg, custom);
            assert_eq!(state.bg, gpui::transparent_black());
        }
        assert_ne!(Button::new("normal").link().palette(cx).rest.fg, custom);
    });
}

#[test]
fn success_and_warning_resolve_at_render_time() {
    let app = themed_app();
    app.update(|cx| {
        let success = Button::new("approve").success();
        let warning = Button::new("revise").warning();
        let solid = Button::new("solid").filled(ButtonVariant::Warning);
        for mode in [treen_theme::ThemeAppearance::Light, treen_theme::ThemeAppearance::Dark] {
            treen_theme::ThemeConfig::for_mode(mode).resolve().unwrap().install(cx);
            let t = cx.theme();
            for (button, fg, rest, hover) in [
                (
                    &success,
                    t.status(StatusColor::Success).text,
                    t.status(StatusColor::Success).soft,
                    t.status(StatusColor::Success).soft_hover,
                ),
                (
                    &warning,
                    t.status(StatusColor::Warning).text,
                    t.status(StatusColor::Warning).soft,
                    t.status(StatusColor::Warning).soft_hover,
                ),
            ] {
                let palette = button.palette(cx);
                assert_eq!(palette.rest.bg, rest);
                assert_ne!(rest, hover);
                assert_eq!(palette.hovered.bg, hover);
                assert_eq!(palette.pressed.bg, hover);
                for state in [palette.rest, palette.hovered, palette.pressed, palette.selected] {
                    assert_eq!(state.fg, fg);
                    assert_eq!(state.border, gpui::transparent_black());
                }
            }
            assert_eq!(solid.palette(cx).rest.bg, t.warning);
            assert_eq!(solid.palette(cx).rest.fg, t.warning_foreground);
            assert_eq!(solid.palette(cx).pressed.bg, t.status(StatusColor::Warning).active);
        }
    });
}

#[test]
fn outlined_status_buttons_keep_the_theme_tint_when_pressed() {
    let app = themed_app();
    app.update(|cx| {
        for mode in [treen_theme::ThemeAppearance::Light, treen_theme::ThemeAppearance::Dark] {
            treen_theme::ThemeConfig::for_mode(mode).resolve().unwrap().install(cx);
            let t = cx.theme();
            for (variant, fill, text, edge) in [
                (
                    ButtonVariant::Destructive,
                    t.status(StatusColor::Destructive).soft_hover,
                    t.status(StatusColor::Destructive).text,
                    t.destructive,
                ),
                (
                    ButtonVariant::Success,
                    t.status(StatusColor::Success).soft_hover,
                    t.status(StatusColor::Success).text,
                    t.success,
                ),
                (
                    ButtonVariant::Warning,
                    t.status(StatusColor::Warning).soft_hover,
                    t.status(StatusColor::Warning).text,
                    t.warning,
                ),
            ] {
                let colors = Button::new("action").with_variant(variant).outline().palette(cx);
                assert_eq!(colors.pressed.bg, fill);
                assert_eq!(colors.selected.bg, fill);
                assert_eq!(colors.pressed.fg, text);
                assert_eq!(colors.pressed.border, edge.opacity(0.4));
            }
        }
    });
}

#[test]
fn custom_colors_keep_the_same_border_across_interactions() {
    let app = themed_app();
    app.update(|cx| {
        let theme = cx.theme();
        for border in [None, Some(theme.border)] {
            let custom = ButtonColors {
                bg: theme.success,
                fg: theme.success_foreground,
                hover: theme.status(StatusColor::Success).hover,
                active: theme.status(StatusColor::Success).active,
                border,
            };
            let colors = Button::new("approve").primary().outline().colors(custom).palette(cx);
            for (state, bg) in [
                (colors.rest, custom.bg),
                (colors.hovered, custom.hover),
                (colors.pressed, custom.active),
                (colors.selected, custom.active),
            ] {
                assert_eq!(state.bg, bg);
                assert_eq!(state.fg, custom.fg);
                assert_eq!(state.border, border.unwrap_or(custom.bg));
            }
        }
    });
}

struct Form {
    save: FocusHandle,
    cancel: FocusHandle,
    submits: usize,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .tab_group()
            .child(
                Button::new("save")
                    .label("Save")
                    .primary()
                    .track_focus(&self.save)
                    .loading(self.submits > 0)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.submits += 1;
                        cx.notify();
                    })),
            )
            .child(Button::new("disabled").label("Delete").tab_index(0).disabled(true))
            .child(Button::new("skip").label("Help").tab_index(0).tab_stop(false))
            .child(Button::new("cancel").label("Cancel").track_focus(&self.cancel))
    }
}

#[test]
fn saving_blocks_repeat_submits_and_tab_skips_inactive_buttons() {
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    let window = app
        .open_window(
            size(px(480.), px(180.)),
            crate::init(|_, cx| Form {
                save: cx.focus_handle(),
                cancel: cx.focus_handle(),
                submits: 0,
            }),
        )
        .unwrap();
    let view = window.read_with(&app, |root, _| root.content().clone()).unwrap();
    app.update_window(window.into(), |_, w, cx| {
        let save = view.read(cx).save.clone();
        let cancel = view.read(cx).cancel.clone();
        save.focus(w, cx);
        w.draw(cx).clear(cx);
        for key in ["enter", "enter", "space"] {
            let keystroke = Keystroke::parse_with_os(key, cx.platform_info().os).unwrap();
            w.dispatch_keystroke(keystroke.clone(), cx);
            w.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(view.read(cx).submits, 1);
        }
        assert!(save.is_focused(w));
        w.focus_next(cx);
        assert!(cancel.is_focused(w));
        w.draw(cx).clear(cx);
        w.focus_prev(cx);
        assert!(cancel.is_focused(w));
    })
    .unwrap();
}

#[test]
fn inherited_and_overridden_buttons_follow_live_theme_changes() {
    let app = themed_app();
    app.update(|cx| {
        let primary = Button::new("primary").primary();
        let solid = Button::new("ok").filled(ButtonVariant::Success);
        let link = Button::new("link").link();
        let mut config = treen_theme::ThemeConfig::default();
        config.colors.primary = config.colors.info;
        config.resolve().unwrap().install(cx);
        let t = cx.theme();
        let palette = primary.palette(cx);
        assert_eq!(palette.rest.bg, t.primary);
        assert_eq!(palette.rest.border, gpui::transparent_black());
        assert_eq!(palette.hovered.bg, t.primary.opacity(0.8));
        assert_eq!(palette.pressed.bg, t.primary.opacity(0.8));
        let old_success = solid.palette(cx).rest.bg;
        let old_link = link.palette(cx).rest.fg;

        let mut config = treen_theme::ThemeConfig::for_mode(treen_theme::ThemeAppearance::Dark);
        config.colors.primary = config.colors.success;
        config.resolve().unwrap().install(cx);
        let t = cx.theme();
        let palette = primary.palette(cx);
        assert_eq!(t.primary, t.success);
        assert_eq!(palette.rest.bg, t.primary);
        assert_eq!(palette.rest.border, gpui::transparent_black());
        assert_ne!(solid.palette(cx).rest.bg, old_success);
        assert_eq!(solid.palette(cx).rest.bg, t.success);
        assert_eq!(solid.palette(cx).hovered.bg, t.status(StatusColor::Success).hover);
        assert_ne!(link.palette(cx).rest.fg, old_link);
        assert_eq!(link.palette(cx).rest.fg, t.primary);
    });
}

#[test]
fn assistive_technology_gets_the_button_name_and_only_enabled_actions() {
    struct Actions;

    impl Render for Actions {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(
                    Button::new("copy")
                        .icon(crate::IconName::Copy)
                        .tooltip("Copy")
                        .on_click(|_, _, _| {}),
                )
                .child(
                    Button::new("save")
                        .label("Save")
                        .tooltip("Save file")
                        .a11y_synthetic_children(|tree| tree.parent_node().set_description("Saving file"))
                        .loading(true)
                        .on_click(|_, _, _| {}),
                )
                .child(
                    Button::new("exit")
                        .label("Close")
                        .accessibility_label("Close tab")
                        .on_click(|_, _, _| {}),
                )
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Actions);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
        let nodes = crate::tests::accessibility_nodes(w);
        for (name, enabled) in [("Copy", true), ("Save", false), ("Close tab", true)] {
            let button = nodes
                .values()
                .map(|n| &n["aria"])
                .find(|a| a["role"] == "Button" && a["label"] == name)
                .unwrap();
            if name == "Save" {
                assert_eq!(button["description"], "Saving file");
            }
            let click = button["on_action"]
                .as_array()
                .is_some_and(|actions| actions.iter().any(|a| a == "Click"));
            assert_eq!(click, enabled, "{name}");
        }
    });
}

#[test]
fn button_defaults_preserve_styled_and_direct_interactivity_overrides() {
    struct Buttons;

    impl Render for Buttons {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut direct = Button::new("direct").label("Two");
            direct.interactivity().base_style.size.width = Some(px(111.).into());
            div()
                .flex()
                .child(
                    div()
                        .debug_selector(|| "styled".into())
                        .child(Button::new("styled").label("One").w(px(93.))),
                )
                .child(div().debug_selector(|| "direct".into()).child(direct))
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Buttons);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert_eq!(cx.debug_bounds("styled").unwrap().size.width, px(93.));
    assert_eq!(cx.debug_bounds("direct").unwrap().size.width, px(111.));
}

#[test]
fn narrow_buttons_keep_the_full_accessible_label_and_their_requested_width() {
    struct Labels;

    impl Render for Labels {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().children(
                ["保存所有未提交的更改", "Save all changes", "Save\nchanges"].map(|text| {
                    Button::new(text)
                        .label(text)
                        .w(px(60.))
                        .debug_selector(move || text.into())
                }),
            )
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Labels);
    cx.simulate_accessibility_activation();
    let nodes = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        crate::tests::accessibility_nodes(w)
    });
    for label in ["保存所有未提交的更改", "Save all changes", "Save\nchanges"] {
        assert_eq!(cx.debug_bounds(label).unwrap().size.width, px(60.));
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["role"] == "Button" && node["aria"]["label"] == label)
        );
    }
}

#[test]
fn pressed_color_survives_dragging_out_until_release() {
    use gpui::{App, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, point};

    struct Actions;
    impl Render for Actions {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().child(
                Button::new("save")
                    .primary()
                    .outline()
                    .label("Save")
                    .tooltip("Save changes")
                    .on_click(|_, _, _| panic!("released outside the button")),
            )
        }
    }

    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    let window = app
        .open_window(size(px(480.), px(160.)), crate::init(|_, _| Actions))
        .unwrap();
    app.update_window(window.into(), |_, w, cx| {
        let colors = Button::new("save").primary().outline().palette(cx);
        let check = |w: &mut Window, cx: &mut App, color: gpui::Hsla| {
            w.draw(cx).clear(cx);
            assert!(w.painted_quads().iter().any(|q| q.background == color.into()));
        };
        let inside = point(px(6.), px(10.));
        let outside = point(px(450.), px(110.));
        let button = MouseButton::Left;
        w.simulate_mouse_move(outside, cx);
        check(w, cx, colors.rest.bg);
        w.simulate_mouse_move(inside, cx);
        check(w, cx, colors.hovered.bg);
        w.dispatch_event(
            MouseDownEvent {
                button,
                position: inside,
                click_count: 1,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        check(w, cx, colors.pressed.bg);
        w.dispatch_event(
            MouseMoveEvent {
                position: outside,
                pressed_button: Some(button),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        check(w, cx, colors.pressed.bg);
        w.dispatch_event(
            MouseUpEvent {
                button,
                position: outside,
                click_count: 1,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        check(w, cx, colors.rest.bg);
    })
    .unwrap();
}
