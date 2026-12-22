//! One redraw workload for comparing headless component scenes.

use gpui::{AnyWindowHandle, HeadlessAppContext, Result};
use std::{fmt::Display, time::Instant};

pub fn redraw(app: &mut HeadlessAppContext, window: AnyWindowHandle, label: impl Display) -> Result<()> {
    let mut samples = Vec::with_capacity(300);
    for frame in 0..350 {
        let start = Instant::now();
        app.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })?;
        if frame >= 50 {
            samples.push(start.elapsed());
        }
    }
    samples.sort_unstable();
    println!("{label} (300 frames) p50 {:?}, p95 {:?}", samples[149], samples[284]);
    Ok(())
}
