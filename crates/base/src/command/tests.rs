use super::{CommandEntry, CommandGroup, CommandLine, CommandState};
use crate::Step;
use gpui::{AppContext, Entity, SharedString, TestAppContext, VisualTestContext};

#[derive(Clone)]
struct Entry {
    label: &'static str,
    keywords: Vec<SharedString>,
    disabled: bool,
}

impl CommandEntry for Entry {
    fn label(&self) -> SharedString {
        self.label.into()
    }
    fn keywords(&self) -> &[SharedString] {
        &self.keywords
    }
    fn disabled(&self) -> bool {
        self.disabled
    }
}

fn entry(label: &'static str) -> Entry {
    Entry {
        label,
        keywords: Vec::new(),
        disabled: false,
    }
}

fn groups() -> Vec<CommandGroup<Entry>> {
    vec![
        CommandGroup::new("Suggestions").item(entry("Calendar")).item(Entry {
            disabled: true,
            ..entry("Calculator")
        }),
        CommandGroup::untitled().item(entry("Open Recent File")),
        CommandGroup::new("Settings").items([
            Entry {
                keywords: vec!["account".into()],
                ..entry("Profile")
            },
            entry("Theme: Dark"),
        ]),
    ]
}

fn state(cx: &mut VisualTestContext) -> Entity<CommandState<Entry>> {
    cx.update(|window, cx| cx.new(|cx| CommandState::new(groups(), window, cx)))
}

fn search(state: &Entity<CommandState<Entry>>, query: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let input = state.read(cx).input().clone();
        input.update(cx, |input, cx| input.replace_all(query, window, cx));
    });
}

#[test]
fn the_query_matches_every_word_in_labels_or_keywords_and_hides_empty_groups() {
    use CommandLine::{Heading, Item};
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let state = state(cx);
    cx.update(|_, cx| {
        let s = state.read(cx);
        assert_eq!(
            s.lines(),
            [Heading(0), Item(0), Item(1), Item(2), Heading(2), Item(3), Item(4)]
        );
        assert_eq!(s.highlighted(), Some(0));
        let starts: Vec<_> = (0..s.lines().len()).filter(|&line| s.starts_group(line)).collect();
        assert_eq!(starts, [0, 3, 4]);
    });
    for (query, lines, highlighted) in [
        ("  DARK the ", vec![Heading(2), Item(4)], Some(4)),
        ("ACCOUNT", vec![Heading(2), Item(3)], Some(3)),
        ("recent", vec![Item(2)], Some(2)),
        ("calcu", vec![Heading(0), Item(1)], None),
        ("profile dark", vec![], None),
    ] {
        search(&state, query, cx);
        cx.update(|_, cx| {
            let s = state.read(cx);
            assert_eq!(s.lines(), lines, "{query}");
            assert_eq!(s.highlighted(), highlighted, "{query}");
            assert_eq!(
                s.confirm().map(|item| item.label),
                highlighted.map(|i| s.items[i].label)
            );
        });
    }
}

#[test]
fn search_keeps_word_boundaries_and_unicode_case_mapping_across_fields() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let state = state(cx);
    cx.update(|_, cx| {
        let items = [
            Entry {
                keywords: vec!["File".into(), "Recent".into()],
                ..entry("Open")
            },
            Entry {
                keywords: vec!["ΟΣ".into(), "CAFÉ".into()],
                ..entry("文档")
            },
        ];
        state.update(cx, |s, cx| {
            s.set_groups(vec![CommandGroup::untitled().items(items)], cx)
        });
    });
    search(&state, "   ", cx);
    cx.update(|_, cx| assert!(state.read(cx).search_text.is_none()));
    for (query, expected) in [
        ("recent OPEN file", Some(0)),
        ("openfile", None),
        ("filerecent", None),
        ("café 文档 ος", Some(1)),
        ("文档 open", None),
    ] {
        search(&state, query, cx);
        cx.update(|_, cx| assert_eq!(state.read(cx).highlighted(), expected, "{query}"));
    }
}

#[test]
fn the_highlight_skips_headings_and_disabled_commands_and_wraps() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let state = state(cx);
    cx.update(|_, cx| {
        state.update(cx, |s, cx| {
            for (step, expected) in [
                (Step::Next, 2),
                (Step::Next, 3),
                (Step::Next, 4),
                (Step::Next, 0),
                (Step::Previous, 4),
            ] {
                s.move_highlight(step, cx);
                assert_eq!(s.highlighted(), Some(expected));
            }
        });
    });
}

#[test]
fn stale_hidden_and_disabled_rows_cannot_run_and_reset_restores_the_list() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let state = state(cx);
    let before = cx.update(|_, cx| {
        let s = state.read(cx);
        assert!(s.pick(0, s.revision).is_none()); // Heading
        assert!(s.pick(2, s.revision).is_none()); // Disabled
        assert_eq!(s.pick(1, s.revision).unwrap().label, "Calendar");
        assert_eq!(s.pick(5, s.revision).unwrap().label, "Profile");
        s.revision
    });
    search(&state, "dark", cx);
    cx.update(|window, cx| {
        let s = state.read(cx);
        assert!(s.pick(1, before).is_none());
        assert!(s.pick(5, s.revision).is_none());
        assert_eq!(s.pick(1, s.revision).unwrap().label, "Theme: Dark");
        state.update(cx, |s, cx| s.reset(window, cx));
        let s = state.read(cx);
        assert_eq!(s.lines().len(), 7);
        assert_eq!(s.highlighted(), Some(0));
        assert!(s.input().read(cx).value().is_empty());
    });
}

#[test]
fn replacing_the_commands_keeps_the_query() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let state = state(cx);
    search(&state, "dark", cx);
    cx.update(|_, cx| {
        state.update(cx, |s, cx| {
            s.set_groups(
                vec![CommandGroup::new("Appearance").items([entry("Light"), entry("Darker")])],
                cx,
            );
            assert_eq!(s.lines(), [CommandLine::Heading(0), CommandLine::Item(1)]);
            assert_eq!(s.confirm().unwrap().label, "Darker");
        });
    });
}
