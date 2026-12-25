//! Measure the first search and a refinement on the same command list, without drawing.

use gpui::{AppContext as _, TestAppContext};
use std::time::Instant;
use treen_ui::{CommandGroup, CommandItem, CommandState};

const ITEMS: usize = 10_000;

fn main() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let mut first = Vec::with_capacity(100);
    let mut cached = Vec::with_capacity(100);
    for i in 0..110 {
        let items =
            (0..ITEMS).map(|id| CommandItem::new(format!("Open document {id:05}")).keywords(["Navigation", "Search"]));
        let groups = vec![CommandGroup::new("Files").items(items)];
        let state = cx.update(|w, cx| cx.new(|cx| CommandState::new(groups, w, cx)));
        let input = cx.update(|_, cx| state.read(cx).input().clone());
        for (query, lines, samples) in [
            ("navigation", ITEMS + 1, &mut first),
            ("NAVIGATION 9876", 2, &mut cached),
        ] {
            let start = Instant::now();
            cx.update(|w, cx| input.update(cx, |s, cx| s.replace_all(query, w, cx)));
            let elapsed = start.elapsed();
            assert_eq!(cx.update(|_, cx| state.read(cx).lines().len()), lines);
            if i >= 10 {
                samples.push(elapsed);
            }
        }
    }
    for (label, mut samples) in [("first", first), ("cached", cached)] {
        samples.sort_unstable();
        println!(
            "Command {label} ({ITEMS} items) p50 {:?}, p95 {:?}",
            samples[49], samples[94]
        );
    }
}
