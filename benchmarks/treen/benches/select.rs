//! Refresh a multi-select with stable IDs, excluding data construction and drawing.

use gpui::{AppContext as _, TestAppContext};
use std::{
    collections::HashSet,
    hash::{BuildHasher, BuildHasherDefault, DefaultHasher},
    time::Instant,
};
use treen_base::select::{SelectItem, SelectState};

const ITEMS: usize = 10_000;

fn options() -> Vec<SelectItem> {
    (0..ITEMS)
        .map(|id| SelectItem::new(format!("id-{id:05}"), "Option"))
        .collect()
}

fn main() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let original = options();
        let mut reversed = original.clone();
        reversed.reverse();
        let mut shuffled = original.clone();
        let hasher = BuildHasherDefault::<DefaultHasher>::default();
        shuffled.sort_by_cached_key(|item| hasher.hash_one(item.value.as_str()));
        let mut swapped = original.clone();
        swapped.swap(0, ITEMS - 1);
        for (order, from, to, count) in [
            ("stable", &original, &original, 1000),
            ("reversed", &original, &reversed, 1000),
            ("shuffled", &original, &shuffled, 1000),
            ("swap first and last", &original, &swapped, 1000),
            // Check both sides of the crossover between scanning and indexing.
            ("shuffled", &original, &shuffled, 80),
            ("shuffled", &original, &shuffled, 100),
            // A spurious highlight on the first reversed row would scan the entire menu on return.
            ("restore from reversed", &reversed, &original, 1),
            ("restore from reversed", &reversed, &original, 10),
        ] {
            let stride = ITEMS / count;
            let selected: HashSet<_> = original.iter().step_by(stride).map(|item| &item.value).collect();
            let state = cx.new(|cx| {
                SelectState::new(original.clone(), None, cx)
                    .multiple(true)
                    .selected_indices((0..ITEMS).step_by(stride))
            });
            let expected: Vec<_> = to
                .iter()
                .filter(|item| selected.contains(&item.value))
                .map(|item| item.value.clone())
                .collect();
            assert_eq!(expected.len(), count);
            let mut samples = Vec::with_capacity(100);
            for i in 0..110 {
                state.update(cx, |state, cx| state.set_items(from.clone(), window, cx));
                let items = to.clone();
                let start = Instant::now();
                state.update(cx, |state, cx| state.set_items(items, window, cx));
                let elapsed = start.elapsed();
                assert_eq!(state.read(cx).selected_values(), expected);
                if i >= 10 {
                    samples.push(elapsed);
                }
            }
            samples.sort_unstable();
            println!(
                "Select {order} ({count} selected, 100 refreshes) p50 {:?}, p95 {:?}",
                samples[49], samples[94]
            );
        }
    });
}
