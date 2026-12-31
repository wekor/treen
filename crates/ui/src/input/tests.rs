use crate::tests::{accessibility_nodes, press, themed_app};
use crate::{Input, InputState, NumberInput, Textarea, TextareaState};
use gpui::{
    AppContext, Context, Entity, EntityInputHandler as _, Focusable as _, IntoElement, ParentElement, Render, Styled,
    Window, div, px,
};
use treen_base::input::ClipboardAction;

struct Fields {
    name: Entity<InputState>,
    password: Entity<InputState>,
    count: Entity<InputState>,
    notes: Entity<TextareaState>,
}

impl Fields {
    fn new<V: 'static>(w: &mut Window, cx: &mut Context<V>) -> Self {
        Self {
            name: cx.new(|cx| InputState::new(w, cx).default_value("example")),
            password: cx.new(|cx| InputState::new(w, cx).masked(true).default_value("private")),
            count: cx.new(|cx| InputState::new(w, cx).default_value("2").min(1.).max(3.)),
            notes: cx.new(|cx| TextareaState::new(w, cx).rows(2)),
        }
    }
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(240.))
            .flex()
            .flex_col()
            .child(Input::new(&self.name).accessibility_label("Name"))
            .child(Input::new(&self.password).accessibility_label("Password").mask_toggle())
            .child(NumberInput::new(&self.count).accessibility_label("Quantity"))
            .child(Textarea::new(&self.notes).accessibility_label("Notes"))
    }
}

#[test]
fn editor_focus_uses_one_unfilled_outline_outside_the_field() {
    use crate::ActiveTheme as _;

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(Fields::new);
    cx.update(|w, cx| {
        let fields = view.read(cx);
        let handles = [
            fields.name.focus_handle(cx),
            fields.count.focus_handle(cx),
            fields.notes.focus_handle(cx),
        ];
        for (focus, height) in handles.into_iter().zip([32., 32., 64.]) {
            focus.focus(w, cx);
            w.draw(cx).clear(cx);
            let color = cx.theme().ring.opacity(0.5);
            let mut outlines = w.painted_quads().into_iter().filter(|q| q.border_color == color);
            let ring = outlines.next().expect("focus outline");
            // GPUI can split one rounded outline into multiple clipped quads.
            assert!(outlines.all(|part| part.bounds == ring.bounds));
            assert!(ring.background.is_transparent());
            assert_eq!(ring.border_widths.left.as_f32(), w.scale_factor());
            assert_eq!(ring.bounds.size.width.as_f32(), 242. * w.scale_factor());
            assert_eq!(ring.bounds.size.height.as_f32(), (height + 2.) * w.scale_factor());
            assert_eq!(ring.corner_radii.top_left.as_f32(), 11. * w.scale_factor());
        }
    });
}

#[test]
fn an_active_selection_follows_the_theme_across_repaints() {
    use treen_theme::{ThemeAppearance, ThemeConfig};

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(Fields::new);
    cx.update(|w, cx| {
        view.read(cx).name.focus_handle(cx).focus(w, cx);
        w.draw(cx).clear(cx);
    });
    cx.dispatch_action(ClipboardAction::SelectAll);
    cx.update(|w, cx| {
        for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
            let mut config = ThemeConfig::for_mode(mode);
            let color = config.colors.success.opacity(0.25);
            config.colors.insert("text-selection", color);
            config.resolve().unwrap().install(cx);
            w.draw(cx).clear(cx);
            assert!(w.painted_quads().iter().any(|q| q.background.as_solid() == Some(color)));
        }
    });
}

#[test]
fn validation_wins_over_focus_and_embedded_search_omits_the_outline() {
    use crate::ActiveTheme as _;
    use treen_theme::{ThemeAppearance, ThemeConfig};

    struct Editors(Fields);
    impl Render for Editors {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(240.))
                .child(Input::new(&self.0.name).invalid(true).rounded(px(6.)))
                .child(Input::new(&self.0.password).disabled(true))
                .child(crate::inline_search(&self.0.count))
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|w, cx| Editors(Fields::new(w, cx)));
    cx.update(|w, cx| {
        for mode in [ThemeAppearance::Light, ThemeAppearance::Dark] {
            let mut config = ThemeConfig::for_mode(mode);
            config.tokens.metrics.focus_halo_width = px(4.);
            config.resolve().unwrap().install(cx);
            let fields = &view.read(cx).0;
            for focus in [fields.name.focus_handle(cx), fields.count.focus_handle(cx)] {
                focus.focus(w, cx);
                w.refresh();
                w.draw(cx).clear(cx);
                let t = cx.theme();
                let (edge, ring, disabled) = if t.is_dark() { (0.5, 0.4, 0.8) } else { (1., 0.2, 0.5) };
                let quads = w.painted_quads();
                assert!(quads.iter().any(|q| q.border_color == t.destructive.opacity(edge)));
                assert!(quads.iter().all(|q| q.border_color != t.ring.opacity(0.5)));
                let outline = quads
                    .iter()
                    .find(|q| q.border_color == t.destructive.opacity(ring))
                    .unwrap();
                assert_eq!(outline.border_widths.left.as_f32(), 3. * w.scale_factor());
                assert_eq!(outline.corner_radii.top_left.as_f32(), 9. * w.scale_factor());
                let fill = t.input.opacity(disabled).opacity(t.tokens().disabled_opacity);
                assert!(quads.iter().any(|q| q.background.as_solid() == Some(fill)));
            }
        }
    });
}

#[test]
fn textarea_submit_shortcut_is_opt_in_and_leaves_composition_to_the_input_method() {
    use crate::InputEvent;
    struct Notes {
        text: Entity<TextareaState>,
        submits: usize,
        read_only: bool,
        disabled: bool,
    }
    impl Render for Notes {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Textarea::new(&self.text)
                .read_only(self.read_only)
                .disabled(self.disabled)
        }
    }
    for opt_in in [false, true] {
        let mut app = themed_app();
        let (host, cx) = app.add_window_view(|w, cx: &mut Context<Notes>| {
            let text = cx.new(|cx| TextareaState::new(w, cx).submit_on_secondary_enter(opt_in));
            cx.subscribe(&text, |host, _, event: &InputEvent, _| {
                if let InputEvent::PressEnter { secondary, shift } = *event {
                    assert!(secondary && !shift);
                    host.submits += 1;
                }
            })
            .detach();
            Notes {
                text,
                submits: 0,
                read_only: false,
                disabled: false,
            }
        });
        let shortcut = cx.update(|w, cx| {
            host.read(cx).text.focus_handle(cx).focus(w, cx);
            w.draw(cx).clear(cx);
            if cx.platform_info().is_mac() {
                "cmd-enter"
            } else {
                "ctrl-enter"
            }
        });
        press(cx, "enter");
        press(cx, "shift-enter");
        press(cx, shortcut);
        cx.update(|w, cx| {
            let text = host.read(cx).text.clone();
            assert_eq!(text.read(cx).value(), if opt_in { "\n\n" } else { "\n\n\n" });
            assert_eq!(host.read(cx).submits, usize::from(opt_in));
            text.update(cx, |s, cx| s.replace_and_mark_text_in_range(None, "候选", None, w, cx));
        });
        press(cx, shortcut);
        cx.update(|w, cx| {
            assert!(host.read(cx).text.read(cx).is_composing());
            host.update(cx, |h, cx| {
                h.read_only = true;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        press(cx, shortcut);
        cx.update(|w, cx| {
            host.update(cx, |h, cx| {
                h.read_only = false;
                h.disabled = true;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        press(cx, shortcut);
        cx.update(|_, cx| assert_eq!(host.read(cx).submits, usize::from(opt_in)));
    }
}

#[test]
fn keyboard_edit_menus_belong_to_the_focused_editor_and_preserve_its_selection() {
    use crate::menu::{ContextMenuExt as _, PopupMenuItem, context_menus};
    struct Editors(Fields);
    impl Render for Editors {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .w(px(260.))
                .child(Input::new(&self.0.name).read_only(true))
                .child(Input::new(&self.0.password))
                .child(NumberInput::new(&self.0.count))
                .child(Textarea::new(&self.0.notes))
                .context_menu(|menu, _, _| menu.item(PopupMenuItem::new("Parent")))
                .children(context_menus(w, cx))
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|w, cx| Editors(Fields::new(w, cx)));
    cx.simulate_accessibility_activation();
    let fields = cx.update(|_, cx| {
        let f = &view.read(cx).0;
        [
            f.name.focus_handle(cx),
            f.password.focus_handle(cx),
            f.count.focus_handle(cx),
            f.notes.focus_handle(cx),
        ]
    });
    for (i, focus) in fields.into_iter().enumerate() {
        cx.update(|w, cx| {
            focus.focus(w, cx);
            w.draw(cx).clear(cx);
        });
        cx.dispatch_action(ClipboardAction::SelectAll);
        press(cx, "shift-f10");
        cx.update(|w, _| {
            let nodes = accessibility_nodes(w);
            let items = nodes.values().map(|n| &n["aria"]).filter(|n| n["role"] == "MenuItem");
            let enabled = |name| {
                items.clone().find(|n| n["label"] == name).unwrap()["on_action"]
                    .as_array()
                    .is_some_and(|actions| actions.iter().any(|a| a == "Click"))
            };
            assert_eq!(items.clone().count(), 4);
            assert_eq!(enabled(crate::tr("common.cut")), i == 2);
            assert_eq!(enabled(crate::tr("common.copy")), matches!(i, 0 | 2));
            assert_eq!(enabled(crate::tr("common.paste")), i != 0);
        });
        press(cx, if i == 0 { "enter" } else { "escape" });
        cx.update(|w, cx| {
            assert!(context_menus(w, cx).is_none());
            assert!(focus.is_focused(w));
        });
        if i == 0 {
            assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("example"));
        }
    }
    // The IME owns the active editor. Neither its menu nor the parent's may take focus.
    let notes = cx.update(|w, cx| {
        let notes = view.read(cx).0.notes.clone();
        notes.update(cx, |s, cx| s.replace_and_mark_text_in_range(None, "候选", None, w, cx));
        notes
    });
    press(cx, "shift-f10");
    cx.update(|w, cx| {
        assert!(context_menus(w, cx).is_none());
        assert!(notes.focus_handle(cx).is_focused(w));
        assert!(notes.read(cx).is_composing());
        use ClipboardAction::*;
        for action in [Copy, Cut, Paste, SelectAll] {
            assert!(!notes.read(cx).can_perform(action));
        }
    });
}

#[test]
fn clipboard_actions_obey_password_protection_even_after_revealing() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(Fields::new);
    cx.update(|w, cx| {
        view.read(cx).name.focus_handle(cx).focus(w, cx);
        w.draw(cx).clear(cx);
    });
    cx.dispatch_action(ClipboardAction::SelectAll);
    cx.dispatch_action(ClipboardAction::Cut);
    assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("example"));
    cx.update(|_, cx| assert!(view.read(cx).name.read(cx).value().is_empty()));
    cx.dispatch_action(ClipboardAction::Paste);
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).name.read(cx).value(), "example");
        view.read(cx)
            .password
            .clone()
            .update(cx, |s, cx| s.toggle_masked(w, cx));
        w.draw(cx).clear(cx);
    });
    cx.dispatch_action(ClipboardAction::SelectAll);
    cx.dispatch_action(ClipboardAction::Cut);
    cx.dispatch_action(ClipboardAction::Copy);
    assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("example"));
    cx.update(|_, cx| assert_eq!(view.read(cx).password.read(cx).value(), "private"));
}

#[test]
fn accessibility_names_roles_and_numeric_commands_do_not_expose_protected_values() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(Fields::new);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        let password = view.read(cx).password.clone();
        for _ in 0..2 {
            w.refresh();
            w.draw(cx).clear(cx);
            let json = w.debug_a11y_tree_json().unwrap();
            assert!(!json.contains("private"));
            let tree: serde_json::Value = serde_json::from_str(&json).unwrap();
            let nodes = tree["nodes"].as_object().unwrap();
            for (name, role) in [
                ("Name", "TextInput"),
                ("Password", "PasswordInput"),
                ("Quantity", "SpinButton"),
                ("Notes", "MultilineTextInput"),
            ] {
                let field = nodes.values().map(|n| &n["aria"]).find(|a| a["label"] == name).unwrap();
                assert_eq!(field["role"], role);
                if role == "SpinButton" {
                    let actions = field["on_action"].as_array().unwrap();
                    assert!(actions.iter().any(|v| v == "Increment"));
                    assert!(actions.iter().any(|v| v == "Decrement"));
                }
            }
            password.update(cx, |s, cx| s.toggle_masked(w, cx));
        }
    });
}

#[test]
fn ime_bounds_stop_at_the_first_row_without_shortening_the_selection() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(Fields::new);
    cx.update(|w, cx| {
        let field = view.read(cx).notes.clone();
        let text = "🙂周报\n图表\n\n下一行";
        field.update(cx, |s, cx| {
            s.set_value(text, w, cx);
            s.set_selected_text_range(0..0, w, cx);
        });
        w.draw(cx).clear(cx);
        field.update(cx, |s, cx| {
            let end = text.encode_utf16().count();
            let rows = s.selection_bounds_for_range(2..end, Default::default(), w, cx);
            let mut bounds = |range| s.bounds_for_range(range, Default::default(), w, cx).unwrap();
            let first = bounds(2..4);
            assert_eq!(bounds(2..5), first);
            assert_eq!(bounds(2..7), first);
            assert_eq!(bounds(2..end), first);
            assert_eq!(bounds(4..5), bounds(4..4));
            assert_eq!(bounds(8..end), bounds(8..8));
            assert_eq!(rows.len(), 4);
            assert_eq!(first.origin, rows[0].origin);
            assert!(first.right() < rows[0].right());
        });
    });
}

#[test]
fn the_start_of_a_wrapped_row_round_trips_through_the_native_caret_position() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(Fields::new);
    cx.update(|w, cx| {
        let field = view.read(cx).notes.clone();
        let text = "word ".repeat(20);
        field.update(cx, |s, cx| {
            s.focus(w, cx);
            s.set_value(text.clone(), w, cx);
        });
        w.draw(cx).clear(cx);
        field.update(cx, |s, cx| {
            let rows = s.selection_bounds_for_range(0..text.len(), Default::default(), w, cx);
            assert!(rows.len() > 2);
            let at = gpui::point(rows[1].left(), rows[1].center().y);
            let index = s.character_index_for_point(at, w, cx).unwrap();
            let caret = s.bounds_for_range(index..index, Default::default(), w, cx).unwrap();
            assert_eq!(caret.origin, rows[1].origin);
        });
    });
}

#[test]
fn multiline_cursor_reveals_the_last_row_and_moves_back_into_the_viewport() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(Fields::new);
    let field = cx.update(|w, cx| {
        let field = view.read(cx).notes.clone();
        field.update(cx, |s, cx| {
            s.focus(w, cx);
            s.replace_text_in_range(None, "a\nb\nc\nd", w, cx);
        });
        w.draw(cx).clear(cx);
        field
    });
    let last = cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            let bounds = s.bounds_for_range(7..7, Default::default(), w, cx).unwrap();
            let first = s.bounds_for_range(0..0, Default::default(), w, cx).unwrap();
            assert!(first.bottom() < bounds.top());
            bounds
        })
    });
    for _ in 0..3 {
        press(cx, "up");
    }
    cx.update(|w, cx| {
        field.update(cx, |s, cx| {
            let selection = s.selected_text_range(false, w, cx).unwrap();
            assert_eq!(selection.range, 1..1);
            let first = s.bounds_for_range(1..1, Default::default(), w, cx).unwrap();
            assert!(
                first.top() >= last.top() - last.size.height - px(1.),
                "{first:?} {last:?}"
            );
            assert!(first.top() < last.top());
        })
    });
}

#[test]
fn read_only_mode_preserves_copy_and_navigation_but_rejects_all_edits() {
    struct Host {
        field: Entity<InputState>,
        locked: bool,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Input::new(&self.field).cleanable(true).read_only(self.locked)
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|w, cx| Host {
        field: cx.new(|cx| InputState::new(w, cx)),
        locked: false,
    });
    let field = cx.update(|w, cx| {
        let field = view.read(cx).field.clone();
        field.update(cx, |s, cx| {
            s.focus(w, cx);
            s.replace_all("docs/测试", w, cx);
            s.replace_and_mark_text_in_range(None, "temporary", None, w, cx);
        });
        view.update(cx, |host, cx| {
            host.locked = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        field.update(cx, |s, cx| {
            assert!(s.focus_handle(cx).is_focused(w));
            assert!(!s.is_composing());
            assert!(!s.accepts_text_input(w, cx));
            s.replace_and_mark_text_in_range(None, "候选", None, w, cx);
            s.replace_text_in_range(None, "edited", w, cx);
            s.clean(w, cx);
            assert!(!s.is_composing());
        });
        field
    });
    press(cx, "end");
    press(cx, "shift-left");
    cx.dispatch_action(ClipboardAction::Copy);
    assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("试"));
    cx.dispatch_action(ClipboardAction::SelectAll);
    cx.dispatch_action(ClipboardAction::Cut);
    assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("试"));
    cx.dispatch_action(ClipboardAction::Paste);
    press(cx, "backspace");
    press(cx, "delete");
    let undo = cx.update(|_, cx| if cx.platform_info().is_mac() { "cmd-z" } else { "ctrl-z" });
    press(cx, undo);
    cx.dispatch_action(ClipboardAction::Copy);
    assert_eq!(cx.read_from_clipboard().unwrap().text().as_deref(), Some("docs/测试"));
    cx.update(|w, cx| {
        assert_eq!(field.read(cx).value(), "docs/测试");
        field.update(cx, |s, cx| s.set_value("updated", w, cx));
        assert_eq!(field.read(cx).value(), "updated");
        view.update(cx, |host, cx| {
            host.locked = false;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert!(field.read(cx).is_editable());
    });
}

#[test]
fn field_errors_follow_nested_controls_and_clear_without_losing_other_attributes() {
    use crate::{Select, SelectItem, SelectState, form_field};
    struct Host {
        fields: Fields,
        choice: Entity<SelectState>,
        invalid: bool,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let error = self.invalid.then(|| "Check the value".into());
            div()
                .flex()
                .flex_col()
                .child(
                    form_field("Quantity", div().child(NumberInput::new(&self.fields.count)))
                        .required(true)
                        .description("In boxes")
                        .error(error.clone()),
                )
                .child(form_field("Category", Select::new(&self.choice)).error(error.clone()))
                .child(form_field("Notes", Textarea::new(&self.fields.notes)).error(error.clone()))
                .child(
                    form_field(
                        "Account",
                        crate::read_only(&self.fields.name).accessibility_label("Login"),
                    )
                    .error(error),
                )
                .child(form_field("Private", Input::new(&self.fields.password)))
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|w, cx| Host {
        fields: Fields::new(w, cx),
        choice: cx.new(|cx| SelectState::with_value(vec![SelectItem::new("a", "A")], None, cx)),
        invalid: true,
    });
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        for invalid in [true, false] {
            view.update(cx, |s, cx| {
                s.invalid = invalid;
                cx.notify();
            });
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            for (name, role) in [
                ("Quantity", "SpinButton"),
                ("Category", "ComboBox"),
                ("Notes", "MultilineTextInput"),
                ("Login", "TextInput"),
                ("Private", "PasswordInput"),
            ] {
                let aria = nodes
                    .values()
                    .map(|node| &node["aria"])
                    .find(|a| a["label"] == name && a["role"] == role)
                    .unwrap();
                let description = aria["description"].as_str().unwrap_or_default();
                assert_eq!(description.contains("Check the value"), invalid && name != "Private");
                if name == "Quantity" {
                    assert!(description.starts_with("In boxes"));
                    assert_eq!(aria["numeric_value"], 2.0);
                }
            }
        }
    });
}
