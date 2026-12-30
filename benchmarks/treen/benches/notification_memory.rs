//! Check that dismissed notifications do not leave per-card state in the app.

use gpui::*;
use harness::memory::{CountingAllocator, stats};
use std::time::Duration;
use treen_ui::{Notification, push_notification};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new(std::alloc::System);

fn draw(window: &mut Window, cx: &mut App) {
    window.refresh();
    window.draw(cx).clear(cx);
}

fn main() -> Result<()> {
    let mut app = HeadlessAppContext::new(gpui_platform::bench_text_system());
    app.update(|cx| cx.set_reduce_motion(true));
    let handle = app.open_window(
        size(px(harness::WIDTH), px(harness::HEIGHT)),
        treen_ui::init(|_, _| EmptyView),
    )?;
    app.simulate_window_scale_factor_change(handle.into(), 2.);
    let blank = app.update_window(handle.into(), |_, w, cx| {
        draw(w, cx);
        w.painted_quads().len()
    })?;

    // Let the queue expire naturally. Synthetic mouse moves also grow GPUI's
    // input-rate history, which uses wall time instead of the simulated clock.
    let mut sample = |cycles: usize| -> Result<i64> {
        for _ in 0..cycles {
            app.update_window(handle.into(), |_, w, cx| {
                for title in ["First", "Second", "Third"] {
                    push_notification(
                        w,
                        Notification::info("Your profile changes were stored.").title(title),
                        cx,
                    );
                }
                draw(w, cx);
                draw(w, cx);
                assert!(w.painted_quads().len() > blank);
            })?;
            app.run_until_parked();
            app.advance_clock(Duration::from_secs(6));
            app.run_until_parked();
            app.update_window(handle.into(), |_, w, cx| {
                // Retire both frames' layout and paint data before sampling.
                for _ in 0..4 {
                    draw(w, cx);
                }
                assert_eq!(w.painted_quads().len(), blank);
            })?;
            app.run_until_parked();
        }
        Ok(stats().live_bytes())
    };

    let first = sample(1)?;
    let warm = sample(128 - 1)?;
    let end = sample(1024 - 128)?;
    let growth = end - warm;
    println!("cycles,after_close_bytes_since_first");
    println!("128,{}", warm - first);
    println!("1024,{}", end - first);
    // Allow cache fluctuations but reject per-notification growth across 2,688 more IDs.
    assert!(growth < 16 * 1024, "retained {growth} bytes after warm-up");
    Ok(())
}
