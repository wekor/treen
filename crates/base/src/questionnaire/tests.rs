use super::{
    QuestionnaireChoice, QuestionnaireControls, QuestionnaireError, QuestionnaireItem, QuestionnaireSchemaError,
    QuestionnaireShortcuts, QuestionnaireState,
};
use gpui::{AppContext, Focusable, TestAppContext};
use std::rc::Rc;

#[test]
fn invalid_schemas_are_rejected_before_the_first_question_is_mounted() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let item = || QuestionnaireItem::new("a", "A");
        let unavailable = || QuestionnaireChoice::new("x", "Hidden").disabled(true);
        assert_eq!(
            QuestionnaireState::new([item(), item().disabled(true)], cx).err(),
            Some(QuestionnaireSchemaError::DuplicateItem("a".into()))
        );
        let duplicate = item().choices([unavailable(), QuestionnaireChoice::new("x", "Another")]);
        assert_eq!(
            QuestionnaireState::new([duplicate], cx).err(),
            Some(QuestionnaireSchemaError::DuplicateChoice {
                item: "a".into(),
                choice: "x".into()
            })
        );
        let blocked = item().required(true).choices([unavailable()]);
        assert_eq!(
            QuestionnaireState::new([blocked], cx).err(),
            Some(QuestionnaireSchemaError::NoEnabledAnswer("a".into()))
        );
        let choices = (0..100)
            .map(|i| (i.to_string(), "Answer"))
            .chain([("33".to_owned(), "Repeated")]);
        assert!(matches!(
            QuestionnaireState::new([item().choices(choices)], cx),
            Err(QuestionnaireSchemaError::DuplicateChoice { choice, .. }) if choice == "33"
        ));
    });
}

#[test]
fn disabled_choices_still_allow_skipping_or_using_a_text_alternative() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|w, cx| {
        let item = |name| {
            QuestionnaireItem::new(name, "Pick").choices([QuestionnaireChoice::new("x", "Unavailable").disabled(true)])
        };
        let items = [item("skip"), item("type").required(true).input("Other", "")];
        let state = cx.new(|cx| QuestionnaireState::new(items, cx).unwrap());
        QuestionnaireControls::new(&state, w, cx).unwrap().skip(w, cx);
        assert!(state.read(cx).answer("skip", cx).unwrap().skipped);
        let mut last = QuestionnaireControls::new(&state, w, cx).unwrap();
        let field = last.input(cx).unwrap().0.clone();
        assert!(field.focus_handle(cx).is_focused(w));
        field.update(cx, |input, cx| input.replace_all("draft", w, cx));
        let delivered = Rc::new(std::cell::Cell::new(false));
        let submitted = delivered.clone();
        last.submit = Some(Rc::new(move |answers, _, _| {
            assert_eq!(answers[1].text.as_deref(), Some("draft"));
            submitted.set(true);
        }));
        last.confirm(w, cx);
        assert!(delivered.get());
    });
}

#[test]
fn dormant_questions_keep_defaults_and_only_mount_on_first_visit() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|w, cx| {
        let items = [
            QuestionnaireItem::new("start", "Start").default_value("yes"),
            QuestionnaireItem::new("name", "Name").required(true),
            QuestionnaireItem::new("other", "Other")
                .choices([QuestionnaireChoice::new("a", "A").default_checked(true)])
                .input("Custom", "")
                .default_value("a\r\nb"),
            QuestionnaireItem::new("end", "End").default_value("done"),
        ];
        let state = QuestionnaireState::new(items, cx).unwrap();
        assert!(state.pages.iter().all(|page| !page.prepared()));
        let state = cx.new(|_| state);
        let draft = state.read(cx).answer("other", cx).unwrap();
        assert_eq!(draft.text.as_deref(), Some("a b"));
        assert!(draft.choices.is_empty());

        state.update(cx, |s, cx| s.set_current("end", w, cx));
        QuestionnaireControls::new(&state, w, cx).unwrap().confirm(w, cx);
        let form = state.read(cx);
        assert_eq!(form.progress(), (2, 4));
        let input = form.pages[1].input.clone().unwrap();
        assert!(input.focus_handle(cx).is_focused(w));
        assert!(!form.pages[2].prepared());
        input.update(cx, |s, cx| s.replace_all("Alex", w, cx));
        QuestionnaireControls::new(&state, w, cx).unwrap().confirm(w, cx);
        let other = QuestionnaireControls::new(&state, w, cx).unwrap();
        assert_eq!(state.read(cx).answer("other", cx), Some(draft));
        other.previous(w, cx);
        let name = QuestionnaireControls::new(&state, w, cx).unwrap();
        assert_eq!(name.input(cx).unwrap().0, &input);
        assert_eq!(input.read(cx).value(), "Alex");
    });
}

#[test]
fn shortcuts_skip_disabled_choices_and_stop_at_z_or_nine() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|w, cx| {
        let choices = (0..28).map(|i| QuestionnaireChoice::new(i.to_string(), "Choice").disabled(i == 1));
        let item = QuestionnaireItem::new("pick", "Pick").choices(choices);
        let state = cx.new(|cx| QuestionnaireState::new([item], cx).unwrap());
        let mut controls = QuestionnaireControls::new(&state, w, cx).unwrap();
        for (mode, first, second, last, limit) in [
            (QuestionnaireShortcuts::Letters, "A", "B", "Z", 26),
            (QuestionnaireShortcuts::Numbers, "1", "2", "9", 9),
        ] {
            controls.shortcuts = Some(mode);
            let (_, rows) = controls.choices(w, cx);
            let keys = rows.map(|row| row.shortcut).collect::<Vec<_>>();
            assert_eq!(keys[0].as_deref(), Some(first));
            assert!(keys[1].is_none());
            assert_eq!(keys[2].as_deref(), Some(second));
            assert_eq!(keys[limit].as_deref(), Some(last));
            assert!(keys[limit + 1..].iter().all(Option::is_none));
        }
    });
}

#[test]
fn disabled_items_keep_their_drafts_but_leave_progress_and_submission() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|w, cx| {
        let items = [
            QuestionnaireItem::new("a", "A").default_value("first"),
            QuestionnaireItem::new("b", "B").default_value("second").disabled(true),
            QuestionnaireItem::new("c", "C").default_value("third"),
        ];
        let state = cx.new(|cx| QuestionnaireState::new(items, cx).unwrap());
        let old = QuestionnaireControls::new(&state, w, cx).unwrap();
        old.confirm(w, cx);
        old.previous(w, cx);
        assert_eq!(state.read(cx).progress(), (2, 2));
        state.update(cx, |s, cx| {
            s.set_disabled("b", false, w, cx);
            assert_eq!(s.progress(), (3, 3));
            s.set_disabled("c", true, w, cx);
            assert_eq!(s.current().unwrap().name, "b");
            assert_eq!(s.answers(cx)[1].text.as_deref(), Some("second"));
            s.set_disabled("a", true, w, cx);
            assert_eq!(s.progress(), (1, 1));
            s.set_disabled("b", true, w, cx);
            assert_eq!(s.progress(), (0, 0));
            assert!(s.answers(cx).is_empty());
        });
        assert!(QuestionnaireControls::new(&state, w, cx).is_none());
        state.update(cx, |s, cx| s.set_disabled("a", false, w, cx));
        assert_eq!(state.read(cx).answers(cx)[0].text.as_deref(), Some("first"));
    });
}

#[test]
fn final_confirmation_rechecks_earlier_items_and_can_reset_inside_the_callback() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|w, cx| {
        let items = [
            QuestionnaireItem::new("first", "First")
                .required(true)
                .default_value("  "),
            QuestionnaireItem::new("last", "Last").default_value("draft"),
        ];
        let state = cx.new(|cx| QuestionnaireState::new(items, cx).unwrap());
        let first = QuestionnaireControls::new(&state, w, cx).unwrap();
        first.skip(w, cx);
        assert_eq!(state.read(cx).progress(), (1, 2));
        state.update(cx, |s, cx| s.set_current("last", w, cx));
        let mut last = QuestionnaireControls::new(&state, w, cx).unwrap();
        let reset = state.clone();
        last.submit = Some(Rc::new(move |answers, window, cx| {
            assert_eq!(answers.len(), 2);
            assert_eq!(answers[0].text.as_deref(), Some("written"));
            assert!(answers[1].skipped && answers[1].text.is_none());
            reset.update(cx, |s, cx| s.reset(window, cx));
        }));
        last.skip(w, cx);
        assert_eq!(state.read(cx).error(), Some(&QuestionnaireError::Required));
        let field = first.input(cx).unwrap().0.clone();
        assert!(field.focus_handle(cx).is_focused(w));
        field.update(cx, |s, cx| s.replace_all("written", w, cx));
        first.confirm(w, cx);
        assert_eq!(state.read(cx).progress(), (2, 2));
        last.confirm(w, cx);
        assert_eq!(state.read(cx).progress(), (1, 2));
        let answers = state.read(cx).answers(cx);
        assert!(answers[0].text.is_none());
        assert!(!answers[1].skipped);
        assert_eq!(answers[1].text.as_deref(), Some("draft"));
        assert!(state.read(cx).error().is_none());
    });
}

#[test]
fn submission_marks_each_invalid_item_and_returns_to_the_first() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|w, cx| {
        let items = [
            QuestionnaireItem::new("a", "A").required(true),
            QuestionnaireItem::new("b", "B").disabled(true).required(true),
            QuestionnaireItem::new("c", "C"),
        ];
        let state = cx.new(|cx| QuestionnaireState::new(items, cx).unwrap());
        state.update(cx, |s, cx| s.set_current("c", w, cx));
        QuestionnaireControls::new(&state, w, cx).unwrap().confirm(w, cx);
        assert_eq!(state.read(cx).progress(), (1, 2));
        assert_eq!(state.read(cx).error(), Some(&QuestionnaireError::Required));
        state.update(cx, |s, cx| {
            s.set_current("c", w, cx);
            assert_eq!(s.error(), Some(&QuestionnaireError::Unanswered));
            s.set_disabled("b", false, w, cx);
            s.set_current("b", w, cx);
            assert!(s.error().is_none());
        });
    });
}

#[test]
fn only_enabled_defaults_are_used_and_exclusive_text_wins() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let choices = [
            QuestionnaireChoice::new("a", "A").default_checked(true).disabled(true),
            QuestionnaireChoice::new("b", "B").default_checked(true),
            QuestionnaireChoice::new("c", "C").default_checked(true),
        ];
        let items = [
            QuestionnaireItem::new("one", "One").choices(choices.clone()),
            QuestionnaireItem::new("two", "Two")
                .choices(choices.clone())
                .input("Other", "")
                .default_value("more"),
            QuestionnaireItem::new("three", "Three")
                .choices(choices)
                .multiple(true)
                .input("Other", "")
                .default_value("more"),
        ];
        let state = QuestionnaireState::new(items, cx).unwrap();
        let answers = state.answers(cx);
        assert_eq!(answers[0].choices, ["b"]);
        assert!(answers[1].choices.is_empty());
        assert_eq!(answers[1].text.as_deref(), Some("more"));
        assert_eq!(answers[2].choices, ["b", "c"]);
        assert_eq!(answers[2].text.as_deref(), Some("more"));
    });
}
