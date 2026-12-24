//! Refresh a multi-select with stable IDs, excluding data construction and drawing.

use gpui::{AppContext as _, TestAppContext};
use std::time::Instant;
use treen_base::select::{SelectItem, SelectState};

const ITEMS: usize = 10_000;
const STRIDE: usize = 10;

fn options() -> Vec<SelectItem> {
    (0..ITEMS)
        .map(|id| SelectItem::new(format!("id-{id:05}"), "Option"))
        .collect()
}

fn main() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        for reorder in [false, true] {
            let state = cx.new(|cx| {
                SelectState::new(options(), None, cx)
                    .multiple(true)
                    .selected_indices((0..ITEMS).step_by(STRIDE))
            });
            let mut expected = state.read(cx).selected_values();
            assert_eq!(expected.len(), ITEMS / STRIDE);
            let mut samples = Vec::with_capacity(100);
            for i in 0..110 {
                let mut items = options();
                if reorder {
                    if i % 2 == 0 {
                        items.reverse();
                    }
                    expected.reverse();
                }
                let start = Instant::now();
                state.update(cx, |state, cx| state.set_items(items, window, cx));
                let elapsed = start.elapsed();
                assert_eq!(state.read(cx).selected_values(), expected);
                if i >= 10 {
                    samples.push(elapsed);
                }
            }
            samples.sort_unstable();
            let order = if reorder { "reversed" } else { "stable" };
            println!(
                "Select {order} (100 refreshes) p50 {:?}, p95 {:?}",
                samples[49], samples[94]
            );
        }
    });
}
