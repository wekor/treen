use super::{Command, CommandGroup, CommandItem, CommandState, open_command};
use crate::tests::dispatch_key as press;
use crate::{ActiveTheme as _, Size};
use gpui::{
    AnyWindowHandle, App, AppContext, Context, Entity, EntityInputHandler as _, Focusable as _, HeadlessAppContext,
    InputEvent as _, IntoElement, Keystroke, MouseButton, MouseDownEvent, MouseUpEvent, NoopTextSystem,
    ParentElement as _, Pixels, Render, Styled as _, Window, div, point, px, size,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};

type Log = Rc<RefCell<Vec<&'static str>>>;

struct Host {
    command: Entity<CommandState>,
    inline: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let command = self.inline.then(|| {
            Command::new(&self.command)
                .accessibility_label("Commands")
                .empty("Nothing here")
        });
        div().w(px(320.)).children(command)
    }
}

fn groups(log: &Log) -> Vec<CommandGroup> {
    let item = |label: &'static str| {
        let log = log.clone();
        CommandItem::new(label).on_select(move |_, _| log.borrow_mut().push(label))
    };
    vec![
        CommandGroup::new("Suggestions")
            .item(item("Calendar"))
            .item(item("Calculator").disabled(true))
            .item(item("Search Emoji").keywords(["smile"])),
        CommandGroup::new("Settings").item(item("Profile").shortcut(Keystroke::parse("cmd-p").unwrap())),
    ]
}

fn window(inline: bool) -> (HeadlessAppContext, AnyWindowHandle, Entity<CommandState>, Log) {
    window_at_height(inline, 640.)
}

fn window_at_height(inline: bool, height: f32) -> (HeadlessAppContext, AnyWindowHandle, Entity<CommandState>, Log) {
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    let log = Log::default();
    let slot = Rc::new(RefCell::new(None));
    let (commands, created) = (groups(&log), slot.clone());
    let window = app
        .open_window(
            size(px(960.), px(height)),
            crate::init(move |window, cx| {
                let command = cx.new(|cx| CommandState::new(commands, window, cx));
                *created.borrow_mut() = Some(command.clone());
                Host { command, inline }
            }),
        )
        .unwrap();
    let state = slot.borrow_mut().take().unwrap();
    (app, window.into(), state, log)
}

fn redraw(window: &mut Window, cx: &mut App) {
    window.refresh();
    window.draw(cx).clear(cx);
}

fn search(state: &Entity<CommandState>, query: &str, window: &mut Window, cx: &mut App) {
    let input = state.read(cx).input().clone();
    input.update(cx, |input, cx| input.replace_all(query, window, cx));
    redraw(window, cx);
}

fn click(y: Pixels, window: &mut Window, cx: &mut App) {
    let position = point(px(160.), y);
    let (button, click_count) = (MouseButton::Left, 1);
    window.dispatch_event(
        MouseDownEvent {
            position,
            button,
            click_count,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    window.dispatch_event(
        MouseUpEvent {
            position,
            button,
            click_count,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
}

#[test]
fn arrows_and_enter_in_the_search_field_run_enabled_commands() {
    let (mut app, handle, state, log) = window(true);
    app.update_window(handle, |_, window, cx| {
        redraw(window, cx);
        let input = state.read(cx).input().clone();
        input.update(cx, |input, cx| input.focus(window, cx));
        redraw(window, cx);
        press("enter", window, cx);
        press("down", window, cx);
        redraw(window, cx);
        press("enter", window, cx);
        press("up", window, cx);
        press("up", window, cx);
        redraw(window, cx);
        press("enter", window, cx);
        assert_eq!(*log.borrow(), ["Calendar", "Search Emoji", "Profile"]);
    })
    .unwrap();
    // The filter follows the editor's change event, delivered after each update.
    for query in ["smile", "calcu", "zzz"] {
        app.update_window(handle, |_, window, cx| search(&state, query, window, cx))
            .unwrap();
        app.update_window(handle, |_, window, cx| {
            redraw(window, cx);
            press("enter", window, cx);
        })
        .unwrap();
    }
    app.update_window(handle, |_, window, cx| {
        assert_eq!(log.borrow()[3..], ["Search Emoji"]);
        let input = state.read(cx).input().clone();
        assert!(input.read(cx).focus_handle(cx).is_focused(window));
    })
    .unwrap();
}

#[test]
fn composing_a_query_keeps_navigation_keys_in_the_editor() {
    let (mut app, handle, state, log) = window(true);
    app.update_window(handle, |_, window, cx| {
        redraw(window, cx);
        let input = state.read(cx).input().clone();
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.replace_and_mark_text_in_range(None, "pro", None, window, cx);
        });
        redraw(window, cx);
        press("down", window, cx);
        press("enter", window, cx);
        assert!(input.read(cx).is_composing());
        assert_eq!(state.read(cx).highlighted(), Some(0));
        assert!(log.borrow().is_empty());
        input.update(cx, |input, cx| input.unmark_text(window, cx));
    })
    .unwrap();
    app.update_window(handle, |_, window, cx| {
        redraw(window, cx);
        press("enter", window, cx);
        assert_eq!(*log.borrow(), ["Profile"]);
    })
    .unwrap();
}

#[test]
fn a_click_runs_the_command_under_the_pointer_and_keeps_focus_in_the_search_field() {
    let (mut app, handle, state, log) = window(true);
    app.update_window(handle, |_, window, cx| {
        redraw(window, cx);
        let input = state.read(cx).input().clone();
        input.update(cx, |input, cx| input.focus(window, cx));
        redraw(window, cx);
        let theme = cx.theme();
        let row = Size::Medium.control_height(theme);
        // Lines: heading, Calendar, Calculator (disabled), Search Emoji, heading, Profile.
        let top = state.read(cx).scroll().bounds().top();
        let line = |n: f32| top + row * (n + 0.5);
        for n in [0., 2., 3., 5.] {
            click(line(n), window, cx);
            redraw(window, cx);
        }
        assert_eq!(*log.borrow(), ["Search Emoji", "Profile"]);
        assert!(input.read(cx).focus_handle(cx).is_focused(window));
    })
    .unwrap();
}

#[test]
fn group_spacing_scrolls_with_the_results_and_disappears_when_filtered() {
    let (mut app, handle, state, _) = window(true);
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        // Six rows, one group boundary (4 + 1) and the last group's bottom padding.
        assert_eq!(state.read(cx).scroll().bounds().size.height, px(201.));
        search(&state, "profile", w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert_eq!(state.read(cx).scroll().bounds().size.height, px(68.));
    })
    .unwrap();
}

#[test]
fn a_scrollable_palette_includes_the_divider_and_group_padding_in_row_positions() {
    let (mut app, handle, state, _) = window(false);
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        let navigation =
            CommandGroup::new("Navigation").items(["Home", "Inbox", "Documents", "Folders"].map(CommandItem::new));
        let actions = CommandGroup::new("Actions")
            .items(["New File", "New Folder", "Copy", "Cut", "Paste"].map(CommandItem::new));
        state.update(cx, |s, cx| s.set_groups(vec![navigation, actions], cx));
        open_command(&state, w, cx);
        redraw(w, cx);
        for _ in 0..4 {
            state.update(cx, |s, cx| s.move_highlight(treen_base::Step::Next, cx));
        }
        redraw(w, cx);
        let bounds = |color, width| {
            w.painted_quads()
                .iter()
                .find(|q| {
                    q.background.as_solid() == Some(color) && q.bounds.size.width.as_f32() == width * w.scale_factor()
                })
                .unwrap()
                .bounds
                .map(|v| px(v.as_f32() / w.scale_factor()))
        };
        let panel = bounds(cx.theme().popover, 384.);
        let divider = bounds(cx.theme().border, 376.);
        let selected = bounds(cx.theme().muted, 368.);
        assert!(
            w.painted_quads()
                .iter()
                .all(|q| q.border_color != cx.theme().ring.opacity(0.5))
        );
        assert_eq!(panel.size.height, px(332.));
        assert_eq!(divider.top() - panel.top(), px(204.));
        assert_eq!(selected.center().y - panel.top(), px(253.));
    })
    .unwrap();
}

#[test]
fn the_palette_keeps_the_search_field_in_place_when_results_shrink() {
    for height in [640., 300.] {
        let (mut app, handle, state, _) = window_at_height(false, height);
        let initial = app
            .update_window(handle, |_, w, cx| {
                cx.set_reduce_motion(true);
                let commands = CommandGroup::new("Group")
                    .items((0..30).map(|_| CommandItem::new("Other")))
                    .item(CommandItem::new("Only"));
                state.update(cx, |s, cx| s.set_groups(vec![commands], cx));
                open_command(&state, w, cx);
                redraw(w, cx);
                let bounds = state.read(cx).scroll().bounds();
                assert_eq!(bounds.size.width, px(376.));
                assert!(bounds.bottom() <= px(height) - cx.theme().space().s16);
                search(&state, "only", w, cx);
                bounds
            })
            .unwrap();
        app.update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let filtered = state.read(cx).scroll().bounds();
            assert_eq!(filtered.origin, initial.origin);
            assert!(filtered.size.height < initial.size.height);
        })
        .unwrap();
    }
}

#[test]
fn a_configured_palette_closes_before_both_selection_handlers() {
    let (mut app, handle, state, log) = window(false);
    app.update_window(handle, |_, w, cx| {
        let seen = log.clone();
        Command::new(&state)
            .max_height(px(96.))
            .on_select(move |w, cx| {
                assert!(!crate::has_dialog(w, cx));
                seen.borrow_mut().push("Before");
            })
            .open(w, cx);
        redraw(w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert_eq!(state.read(cx).scroll().bounds().size.height, px(96.));
        press("enter", w, cx);
        assert_eq!(*log.borrow(), ["Before", "Calendar"]);
    })
    .unwrap();
}

#[test]
fn the_dialog_focuses_the_search_field_and_closes_before_running_a_command() {
    let (mut app, handle, state, log) = window(false);
    let open = |app: &mut HeadlessAppContext| {
        app.update_window(handle, |_, window, cx| {
            open_command(&state, window, cx);
            redraw(window, cx);
        })
        .unwrap();
        // Focus moves to the first control after the layer mounts.
        app.update_window(handle, |_, window, cx| {
            redraw(window, cx);
            let input = state.read(cx).input().clone();
            assert!(input.read(cx).focus_handle(cx).is_focused(window));
            assert!(input.read(cx).value().is_empty());
            assert_eq!(state.read(cx).highlighted(), Some(0));
        })
        .unwrap();
    };

    open(&mut app);
    app.update_window(handle, |_, window, cx| {
        search(&state, "profile", window, cx);
    })
    .unwrap();
    app.update_window(handle, |_, window, cx| {
        assert_eq!(state.read(cx).highlighted(), Some(3));
        press("escape", window, cx);
        assert!(!crate::has_dialog(window, cx));
        assert!(log.borrow().is_empty());
    })
    .unwrap();

    open(&mut app);
    app.update_window(handle, |_, window, cx| {
        press("down", window, cx);
        redraw(window, cx);
        press("enter", window, cx);
        assert!(!crate::has_dialog(window, cx));
        assert_eq!(*log.borrow(), ["Search Emoji"]);
    })
    .unwrap();
}

mod regressions {
    use super::*;
    use crate::tests::{press as key, themed_app};
    use gpui::Modifiers;
    use treen_base::input::ClipboardAction;

    #[test]
    fn opening_the_same_palette_twice_preserves_the_query_and_runs_once() {
        let (mut app, handle, state, log) = window(false);
        let id = app
            .update_window(handle, |_, w, cx| {
                let id = open_command(&state, w, cx);
                redraw(w, cx);
                id
            })
            .unwrap();
        app.update_window(handle, |_, w, cx| search(&state, "e", w, cx))
            .unwrap();
        app.update_window(handle, |_, w, cx| {
            redraw(w, cx);
            press("down", w, cx);
            assert_eq!(open_command(&state, w, cx), id);
            redraw(w, cx);
            assert_eq!(state.read(cx).input().read(cx).value(), "e");
            press("enter", w, cx);
            assert_eq!(*log.borrow(), ["Search Emoji"]);
            assert!(!crate::has_dialog(w, cx));
        })
        .unwrap();
    }

    #[test]
    fn releasing_the_mouse_after_a_refresh_cannot_run_a_replacement_command() {
        let mut app = themed_app();
        let log = Log::default();
        let (host, cx) = app.add_window_view(|w, cx| Host {
            command: cx.new(|cx| CommandState::new(groups(&log), w, cx)),
            inline: true,
        });
        let at = cx.update(|w, cx| {
            redraw(w, cx);
            let bounds = host.read(cx).command.read(cx).scroll().bounds();
            point(
                bounds.center().x,
                bounds.top() + Size::Medium.control_height(cx.theme()) * 1.5,
            )
        });
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        cx.update(|w, cx| {
            let note = log.clone();
            let replacement =
                CommandItem::new("Replacement").on_select(move |_, _| note.borrow_mut().push("Replacement"));
            let group = CommandGroup::new("Suggestions").item(replacement);
            host.read(cx)
                .command
                .clone()
                .update(cx, |s, cx| s.set_groups(vec![group], cx));
            redraw(w, cx);
        });
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        assert!(log.borrow().is_empty(), "unexpected command: {:?}", log.borrow());
        cx.simulate_click(at, Modifiers::default());
        assert_eq!(*log.borrow(), ["Replacement"]);
    }

    #[test]
    fn the_first_enabled_command_is_visible_after_refresh_and_wrap() {
        let (mut app, handle, state, _) = window(true);
        app.update_window(handle, |_, w, cx| {
            let group = CommandGroup::untitled()
                .items((0..20).map(|_| CommandItem::new("Disabled").disabled(true)))
                .item(CommandItem::new("First"))
                .item(CommandItem::new("Second"));
            state.update(cx, |s, cx| s.set_groups(vec![group], cx));
            state.read(cx).input().focus_handle(cx).focus(w, cx);
            redraw(w, cx);
            let visible = |cx: &App, index: usize| {
                assert_eq!(state.read(cx).highlighted(), Some(index));
                let scroll = state.read(cx).scroll();
                let height = Size::Medium.control_height(cx.theme());
                let y = scroll.offset().y + cx.theme().space().s4 + height * index as f32;
                y >= px(0.) && y + height <= scroll.bounds().size.height
            };
            let initial = visible(cx, 20);
            press("down", w, cx);
            redraw(w, cx);
            let second = visible(cx, 21);
            press("down", w, cx);
            redraw(w, cx);
            let wrapped = visible(cx, 20);
            assert_eq!([initial, second, wrapped], [true; 3]);
        })
        .unwrap();
    }

    #[test]
    fn an_action_dispatched_by_a_palette_command_reaches_the_original_editor() {
        let (mut app, handle, state, _) = window(true);
        let editor = app
            .update_window(handle, |_, w, cx| {
                let editor = state.read(cx).input().clone();
                editor.update(cx, |s, cx| {
                    s.replace_all("cal", w, cx);
                    s.focus(w, cx);
                });
                redraw(w, cx);
                editor
            })
            .unwrap();
        app.update_window(handle, |_, w, cx| {
            assert!(editor.focus_handle(cx).is_focused(w));
            assert!(!editor.read(cx).can_copy());
            let item = CommandItem::new("Select all").on_select(|w, cx| {
                assert!(!crate::has_dialog(w, cx));
                w.dispatch_action(Box::new(ClipboardAction::SelectAll), cx);
            });
            let group = CommandGroup::untitled().item(item);
            let palette = cx.new(|cx| CommandState::new(vec![group], w, cx));
            open_command(&palette, w, cx);
            redraw(w, cx);
        })
        .unwrap();
        app.update_window(handle, |_, w, cx| {
            redraw(w, cx);
            press("enter", w, cx);
            assert!(!crate::has_dialog(w, cx));
        })
        .unwrap();
        app.update_window(handle, |_, _, cx| assert!(editor.read(cx).can_copy()))
            .unwrap();
    }

    #[test]
    fn keyboard_navigation_exposes_the_highlight_to_accessibility() {
        let mut app = themed_app();
        let (host, cx) = app.add_window_view(|w, cx| Host {
            command: cx.new(|cx| CommandState::new(groups(&Log::default()), w, cx)),
            inline: true,
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            host.read(cx).command.read(cx).input().focus_handle(cx).focus(w, cx);
            redraw(w, cx);
        });
        key(cx, "down");
        for (typed, query, expected) in [
            ("", "", Some("Search Emoji")),
            ("pro", "pro", Some("Profile")),
            ("z", "proz", None),
        ] {
            cx.simulate_input(typed);
            cx.update(|w, cx| {
                redraw(w, cx);
                let state = host.read(cx).command.read(cx);
                assert!(state.input().focus_handle(cx).is_focused(w));
                let tree: serde_json::Value = serde_json::from_str(&w.debug_a11y_tree_json().unwrap()).unwrap();
                let focus = tree["gpui_focus"].as_str().unwrap();
                let editor = &tree["nodes"][focus]["aria"];
                assert_eq!(editor["role"], "EditableComboBox");
                assert_eq!(editor["label"], "Commands");
                assert_eq!(editor["value"], query);
                let active = tree["active_descendant_focus"].as_str();
                assert_eq!(
                    active.and_then(|id| tree["nodes"][id]["aria"]["label"].as_str()),
                    expected
                );
                if expected == Some("Profile") {
                    let shortcut = Keystroke::parse("cmd-p").unwrap();
                    let label = crate::Kbd::format_for(&shortcut, cx.platform_info().os);
                    assert_eq!(tree["nodes"][active.unwrap()]["aria"]["keyboard_shortcut"], label);
                }
            });
        }
    }
}
