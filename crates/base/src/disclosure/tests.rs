use super::{AccordionEntry, AccordionOptions, accordion};
use gpui::{Context, IntoElement, ParentElement, Render, TestAppContext, Window};

struct Group {
    entries: [AccordionEntry; 3],
    mounted: Vec<usize>,
}

impl Render for Group {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let options = AccordionOptions {
            required: true,
            ..Default::default()
        };
        let (root, sections) = accordion("group".into(), &self.entries, |entry| entry, options, None, w, cx);
        self.mounted.clear();
        let mut root = root;
        for (index, (header, panel)) in sections.enumerate() {
            root = root.child(header);
            if let Some(panel) = panel {
                self.mounted.push(index);
                root = root.child(panel);
            }
        }
        root
    }
}

#[test]
fn required_group_falls_back_to_the_first_enabled_header_without_changing_host_values() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Group {
        entries: ["first", "second", "third"].map(|key| AccordionEntry {
            key: key.into(),
            open: false,
            disabled: true,
        }),
        mounted: Vec::new(),
    });
    for enabled in [None, Some(1), Some(2)] {
        view.update(cx, |group, cx| {
            for (i, entry) in group.entries.iter_mut().enumerate() {
                entry.disabled = enabled.is_none_or(|first| i < first);
            }
            cx.notify();
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let group = view.read(cx);
            assert_eq!(group.mounted, enabled.as_slice());
            assert!(group.entries.iter().all(|entry| !entry.open));
        });
    }
}
