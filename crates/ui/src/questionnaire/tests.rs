use super::{
    Questionnaire, QuestionnaireAnswer, QuestionnaireChoice, QuestionnaireControls, QuestionnaireItem,
    QuestionnaireShortcuts, QuestionnaireState,
};
use crate::tests::{accessibility_nodes, dispatch_key, themed_app};
use gpui::{
    AppContext, Context, Entity, EntityInputHandler as _, Focusable, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke,
    Modifiers, PlatformInput, Render, Styled, VisualTestContext, Window, point, px,
};

fn press(cx: &mut VisualTestContext, key: &str) {
    cx.update(|w, cx| {
        dispatch_key(key, w, cx);
        w.draw(cx).clear(cx);
    });
}

fn hold(cx: &mut VisualTestContext, key: &str) {
    let keystroke = cx.update(|_, cx| {
        Keystroke::parse_with_os(key, cx.platform_info().os)
            .unwrap()
            .with_simulated_ime()
    });
    for is_held in [false, true, true] {
        cx.update(|w, cx| {
            w.dispatch_event(
                PlatformInput::KeyDown(KeyDownEvent {
                    keystroke: keystroke.clone(),
                    is_held,
                    prefer_character_input: false,
                }),
                cx,
            );
            w.draw(cx).clear(cx);
        });
    }
    cx.update(|w, cx| w.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx));
}

struct Survey {
    state: Entity<QuestionnaireState>,
    submissions: Vec<Vec<QuestionnaireAnswer>>,
    disabled: bool,
}

impl Survey {
    fn new(items: impl IntoIterator<Item = QuestionnaireItem>, cx: &mut Context<Self>) -> Self {
        Self {
            state: cx.new(|cx| QuestionnaireState::new(items, cx).unwrap()),
            submissions: Vec::new(),
            disabled: false,
        }
    }
}

impl Render for Survey {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Questionnaire::new(&self.state)
            .w(px(320.))
            .disabled(self.disabled)
            .shortcuts(QuestionnaireShortcuts::Numbers)
            .on_submit(
                cx.listener(|view, answers: &[QuestionnaireAnswer], _, _| view.submissions.push(answers.to_vec())),
            )
    }
}

#[test]
fn held_enter_cannot_submit_twice_or_confirm_the_next_prefilled_answer() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        let first = QuestionnaireItem::new("start", "Start").choices([("x", "First")]);
        let last = QuestionnaireItem::new("last", "Last").default_value("draft");
        Survey::new([first, last], cx)
    });
    let secondary = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        view.read(cx).state.focus_handle(cx).focus(w, cx);
        if cx.platform_info().is_mac() {
            "cmd-enter"
        } else {
            "ctrl-enter"
        }
    });
    press(cx, "1");
    hold(cx, "enter");
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).state.read(cx).progress(), (2, 2));
        assert!(view.read(cx).submissions.is_empty());
    });
    press(cx, "shift-enter");
    hold(cx, "enter");
    cx.update(|_, cx| assert_eq!(view.read(cx).submissions.len(), 1));
    hold(cx, secondary);
    press(cx, "enter");
    cx.update(|_, cx| {
        let answers = &view.read(cx).submissions;
        assert_eq!(answers.len(), 3);
        assert!(answers.iter().all(|a| a[1].text.as_deref() == Some("draft")));
    });
}

#[test]
fn validation_keeps_typing_in_the_rejected_text_answer() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        let item = QuestionnaireItem::new("pick", "Pick")
            .choices([("a", "Alpha")])
            .input("Other", "")
            .validate(|answer| {
                if answer.text.as_deref() == Some("x") {
                    Err("Too short".into())
                } else {
                    Ok(())
                }
            });
        Survey::new([item], cx)
    });
    cx.simulate_accessibility_activation();
    let state = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let state = view.read(cx).state.clone();
        state.focus_handle(cx).focus(w, cx);
        state
    });
    press(cx, "1");
    press(cx, "down");
    cx.simulate_keystrokes("x");
    press(cx, "enter");
    cx.update(|w, cx| {
        let controls = QuestionnaireControls::new(&state, w, cx).unwrap();
        assert!(controls.input(cx).unwrap().0.focus_handle(cx).is_focused(w));
        assert!(
            accessibility_nodes(w)
                .values()
                .any(|node| { node["aria"]["role"] == "Alert" && node["aria"]["label"] == "Too short" })
        );
    });
    cx.simulate_keystrokes("1");
    press(cx, "enter");
    cx.update(|_, cx| {
        let answer = &view.read(cx).submissions[0][0];
        assert_eq!(answer.text.as_deref(), Some("x1"));
        assert!(answer.choices.is_empty());
        assert!(state.read(cx).error().is_none());
    });
}

#[test]
fn host_navigation_transfers_only_focus_owned_by_the_questionnaire() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        let choice = |name| QuestionnaireItem::new(name, "Pick").choices([("a", "Alpha"), ("b", "Beta")]);
        Survey::new(
            [choice("start"), choice("next"), QuestionnaireItem::new("end", "End")],
            cx,
        )
    });
    let state = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let state = view.read(cx).state.clone();
        state.focus_handle(cx).focus(w, cx);
        state
    });
    press(cx, "1");
    cx.update(|w, cx| {
        state.update(cx, |s, cx| s.set_disabled("start", true, w, cx));
        w.draw(cx).clear(cx);
    });
    press(cx, "2");
    cx.update(|w, cx| {
        assert_eq!(state.read(cx).answer("next", cx).unwrap().choices, ["b"]);
        state.update(cx, |s, cx| s.set_current("end", w, cx));
        w.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("x");
    cx.update(|w, cx| {
        assert_eq!(state.read(cx).answer("end", cx).unwrap().text.as_deref(), Some("x"));
        state.update(cx, |s, cx| s.set_current("next", w, cx));
        w.draw(cx).clear(cx);
    });
    press(cx, "1");
    cx.update(|w, cx| {
        assert_eq!(state.read(cx).answer("next", cx).unwrap().choices, ["a"]);
        // A host can redirect the flow again before the intermediate editor is drawn.
        state.update(cx, |s, cx| {
            s.set_current("end", w, cx);
            s.set_disabled("end", true, w, cx);
        });
        w.draw(cx).clear(cx);
        assert!(state.focus_handle(cx).is_focused(w));
        let elsewhere = cx.focus_handle();
        elsewhere.focus(w, cx);
        state.update(cx, |s, cx| {
            s.set_disabled("end", false, w, cx);
            s.set_disabled("next", true, w, cx);
        });
        w.draw(cx).clear(cx);
        assert!(elsewhere.is_focused(w));
    });
}

#[test]
fn navigation_shortcuts_and_accessible_choices_follow_the_visible_item() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        let first = QuestionnaireItem::new("a", "Pick one").required(true).choices([
            QuestionnaireChoice::new("x", "Unavailable").disabled(true),
            QuestionnaireChoice::new("a", "Alpha").description("First"),
            QuestionnaireChoice::new("b", "Beta"),
        ]);
        let second = QuestionnaireItem::new("b", "Pick two")
            .multiple(true)
            .choices([("c", "Charlie"), ("d", "Delta")])
            .validate(|answer| {
                if answer.choices.len() == 2 {
                    Ok(())
                } else {
                    Err("Select both".into())
                }
            });
        Survey::new([first, second], cx)
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_accessibility_activation();
    let (state, confirm) = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let state = view.read(cx).state.clone();
        state.focus_handle(cx).focus(w, cx);
        (
            state,
            if cx.platform_info().is_mac() {
                "cmd-enter"
            } else {
                "ctrl-enter"
            },
        )
    });
    press(cx, confirm);
    cx.update(|w, cx| {
        assert!(state.read(cx).error().is_some());
        let nodes = accessibility_nodes(w);
        let aria = |role: &str| nodes.values().map(|n| &n["aria"]).find(|a| a["role"] == role).unwrap();
        assert_eq!(aria("RadioGroup")["label"], "Pick one");
        let progress = aria("ProgressIndicator");
        assert_eq!(progress["min_numeric_value"], 0.);
        assert_eq!(progress["numeric_value"], 1.);
        assert_eq!(progress["max_numeric_value"], 2.);
        assert!(aria("Alert")["label"].is_string());
    });
    press(cx, "1");
    cx.update(|w, cx| {
        assert!(state.read(cx).error().is_none());
        let nodes = accessibility_nodes(w);
        let radios = nodes
            .values()
            .map(|n| &n["aria"])
            .filter(|a| a["role"] == "RadioButton")
            .collect::<Vec<_>>();
        assert_eq!(radios.len(), 3);
        for radio in radios {
            assert_eq!(radio["selected"], radio["label"] == "Alpha");
            let shortcut = match radio["label"].as_str() {
                Some("Alpha") => Some("1"),
                Some("Beta") => Some("2"),
                _ => None,
            };
            assert_eq!(radio["keyboard_shortcut"].as_str(), shortcut);
            let clickable = radio["on_action"]
                .as_array()
                .is_some_and(|a| a.iter().any(|a| a == "Click"));
            assert_eq!(clickable, radio["label"] != "Unavailable");
        }
    });
    press(cx, "right");
    press(cx, "enter");
    cx.update(|w, cx| {
        assert_eq!(state.read(cx).progress(), (2, 2));
        assert!(state.focus_handle(cx).is_focused(w));
    });
    press(cx, "left");
    cx.update(|_, cx| assert_eq!(state.read(cx).answers(cx)[0].choices, ["b"]));
    press(cx, "right");
    press(cx, "2");
    press(cx, "enter");
    cx.update(|w, cx| {
        assert!(view.read(cx).submissions.is_empty());
        let nodes = accessibility_nodes(w);
        let mut aria = nodes.values().map(|n| &n["aria"]);
        assert!(
            aria.clone()
                .any(|a| a["role"] == "CheckBox" && a["label"] == "Delta" && a["toggled"] == "True")
        );
        assert!(aria.any(|a| a["role"] == "Alert" && a["label"] == "Select both"));
    });
    // Validation returned focus to Delta, the rejected selection.
    press(cx, "up");
    press(cx, "space");
    press(cx, "enter");
    cx.update(|_, cx| {
        let submissions = &view.read(cx).submissions;
        assert_eq!(submissions.len(), 1);
        assert_eq!(submissions[0][0].choices, ["b"]);
        assert_eq!(submissions[0][1].choices, ["c", "d"]);
    });
}

#[test]
fn text_owns_typing_and_composition_and_can_replace_a_radio_answer() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        let item = QuestionnaireItem::new("a", "Destination")
            .choices([("x", "Default")])
            .input("Other", "Enter a destination");
        Survey::new([item], cx)
    });
    let (state, field) = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let state = view.read(cx).state.clone();
        state.focus_handle(cx).focus(w, cx);
        let field = QuestionnaireControls::new(&state, w, cx)
            .unwrap()
            .input(cx)
            .unwrap()
            .0
            .clone();
        (state, field)
    });
    press(cx, "1");
    press(cx, "down");
    cx.update(|w, cx| {
        assert!(field.focus_handle(cx).is_focused(w));
        assert_eq!(state.read(cx).answers(cx)[0].choices, ["x"]);
        field.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "北京", None, w, cx)
        });
    });
    press(cx, "up");
    press(cx, "enter");
    cx.update(|w, cx| {
        assert!(view.read(cx).submissions.is_empty());
        assert!(field.read(cx).is_composing());
        assert!(field.focus_handle(cx).is_focused(w));
        field.update(cx, |input, cx| input.unmark_text(w, cx));
    });
    cx.simulate_keystrokes("1");
    press(cx, "enter");
    cx.update(|_, cx| {
        let submissions = &view.read(cx).submissions;
        assert_eq!(submissions.len(), 1);
        assert!(submissions[0][0].choices.is_empty());
        assert_eq!(submissions[0][0].text.as_deref(), Some("北京1"));
    });
}

#[test]
fn a_text_only_question_accepts_the_first_key_and_keeps_undo_history_when_revisited() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        let first = QuestionnaireItem::new("first", "First").choices([("a", "Alpha")]);
        let last = QuestionnaireItem::new("last", "Last").required(true);
        Survey::new([first, last], cx)
    });
    let state = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let state = view.read(cx).state.clone();
        state.focus_handle(cx).focus(w, cx);
        state
    });
    press(cx, "1");
    press(cx, "enter");
    cx.simulate_keystrokes("x");
    let undo = cx.update(|w, cx| {
        assert_eq!(state.read(cx).answers(cx)[1].text.as_deref(), Some("x"));
        state.focus_handle(cx).focus(w, cx);
        if cx.platform_info().is_mac() { "cmd-z" } else { "ctrl-z" }
    });
    press(cx, "left");
    press(cx, "right");
    cx.update(|_, cx| assert_eq!(state.read(cx).answers(cx)[1].text.as_deref(), Some("x")));
    press(cx, undo);
    cx.update(|_, cx| assert!(state.read(cx).answers(cx)[1].text.is_none()));
}

#[test]
fn tab_reaches_skip_and_editing_a_skipped_answer_clears_its_status() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        let item = QuestionnaireItem::new("colour", "Colour")
            .choices([("r", "Red"), ("b", "Blue")])
            .input("Custom colour", "Hex code");
        Survey::new([item], cx)
    });
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        assert!(
            nodes
                .values()
                .any(|n| n["aria"]["role"] == "TextInput" && n["aria"]["label"] == "Custom colour")
        );
        w.focus_next(cx);
    });
    press(cx, "2");
    cx.update(|w, cx| {
        let state = view.read(cx).state.clone();
        assert_eq!(state.read(cx).answers(cx)[0].choices, ["b"]);
        let controls = QuestionnaireControls::new(&state, w, cx).unwrap();
        w.focus_next(cx);
        assert!(controls.input(cx).unwrap().0.focus_handle(cx).is_focused(w));
        w.focus_next(cx);
    });
    press(cx, "enter");
    cx.update(|_, cx| {
        let submissions = &view.read(cx).submissions;
        assert_eq!(submissions.len(), 1);
        assert!(submissions[0][0].skipped);
        assert!(submissions[0][0].choices.is_empty());
    });
    press(cx, "1");
    press(cx, "enter");
    cx.update(|_, cx| {
        let submissions = &view.read(cx).submissions;
        assert_eq!(submissions.len(), 2);
        assert!(!submissions[1][0].skipped);
        assert_eq!(submissions[1][0].choices, ["r"]);
    });
}

#[test]
fn clicking_the_far_edge_toggles_a_choice_and_disabling_blocks_input() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        let item = QuestionnaireItem::new("a", "Pick")
            .multiple(true)
            .choices([("a", "Alpha")]);
        Survey::new([item], cx)
    });
    let at = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let bounds = w
            .painted_quads()
            .into_iter()
            .map(|q| q.bounds.map(|p| px(p.as_f32() / w.scale_factor())))
            .find(|b| b.size.width == px(320.) && b.size.height >= px(44.))
            .unwrap();
        point(bounds.right() - px(6.), bounds.center().y)
    });
    cx.simulate_click(at, Modifiers::default());
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).state.read(cx).answers(cx)[0].choices, ["a"]);
        view.update(cx, |s, cx| {
            s.disabled = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    cx.simulate_click(at, Modifiers::default());
    press(cx, "1");
    press(cx, "enter");
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).state.read(cx).answers(cx)[0].choices, ["a"]);
        assert!(view.read(cx).submissions.is_empty());
    });
}
