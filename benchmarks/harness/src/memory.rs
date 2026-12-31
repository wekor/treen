//! Measure Rust heap traffic separately from frame timing.

mod typography;
pub use typography::typography;

use crate::{FRAMES, Host, Scene, WARMUP};
use bench_metrics::AllocationStats;
pub use bench_metrics::CountingAllocator;
use gpui::*;
use std::{cell::Cell, rc::Rc};

const EMPTY_FRAMES: usize = 4;

const REMOUNTS: usize = 8;

pub fn stats() -> AllocationStats {
    bench_metrics::allocation_stats().expect("this benchmark installs CountingAllocator")
}

struct Page {
    scene: Box<dyn Scene>,
    frame: Rc<Cell<Option<usize>>>,
}

impl Scene for Page {
    fn render(&mut self, _: usize, window: &mut Window, cx: &mut Context<Host>) -> AnyElement {
        match self.frame.take() {
            Some(frame) => self.scene.render(frame, window, cx),
            None => div().size_full().into_any_element(),
        }
    }
}

pub fn measure(name: &str, init: fn(&mut App), scene: Box<dyn Scene>) -> Result<()> {
    let mut app = HeadlessAppContext::new(gpui_platform::bench_text_system());
    app.update(init);
    let frame = Rc::new(Cell::new(None));
    let page = Page {
        scene,
        frame: frame.clone(),
    };
    let window = app.open_window(size(px(1200.), px(960.)), |_, cx| {
        cx.new(|_| Host {
            frame: 0,
            scene: Box::new(page),
        })
    })?;
    app.simulate_window_scale_factor_change(window.into(), 2.);
    let result = sample(name, |index| {
        frame.set(index);
        app.update_window(window.into(), |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
            assert!(frame.get().is_none(), "the scene must render every sample");
        })?;
        app.run_until_parked();
        Ok(())
    })?;
    println!("{result}");
    Ok(())
}

fn sample(name: &str, mut draw: impl FnMut(Option<usize>) -> Result<()>) -> Result<String> {
    // Prime fonts and arenas before taking a blank-page baseline. Give GPUI the same
    // number of empty frames at both ends to retire previous-frame layouts and elements.
    for i in 0..WARMUP {
        draw(Some(i))?;
    }
    for _ in 0..EMPTY_FRAMES {
        draw(None)?;
    }
    let empty = stats().live_bytes();
    for i in 0..WARMUP {
        draw(Some(i))?;
    }
    let start = stats().live_bytes();
    let mut allocations = [0; FRAMES];
    let mut bytes = [0; FRAMES];
    let mut high = start;
    for i in 0..FRAMES {
        let before = stats();
        draw(Some(WARMUP + i))?;
        let after = stats();
        allocations[i] = after.allocations - before.allocations;
        bytes[i] = after.allocated_bytes - before.allocated_bytes;
        high = high.max(after.live_bytes());
    }
    let end = stats().live_bytes();
    for _ in 0..EMPTY_FRAMES {
        draw(None)?;
    }
    let removed = stats().live_bytes();
    // Distinguish capacity kept on the first mount from growth on subsequent mounts.
    for _ in 0..REMOUNTS {
        draw(Some(0))?;
        draw(Some(1))?;
        for _ in 0..EMPTY_FRAMES {
            draw(None)?;
        }
    }
    let remount_growth = stats().live_bytes() - removed;
    allocations.sort_unstable();
    bytes.sort_unstable();
    let p50 = FRAMES / 2 - 1;
    let p95 = FRAMES * 95 / 100 - 1;
    Ok(format!(
        "{name},{},{},{},{},{},{},{},{},{remount_growth}",
        allocations[p50],
        allocations[p95],
        bytes[p50],
        bytes[p95],
        end - empty,
        high - empty,
        end - start,
        removed - empty
    ))
}

fn header() {
    println!(
        "scene,allocs_p50,allocs_p95,bytes_p50,bytes_p95,live_bytes,frame_high_bytes,growth_bytes,removed_bytes,remount_growth_bytes"
    );
}

pub fn charts(lib: &str, init: fn(&mut App), new: fn(bool) -> Box<dyn Scene>) -> Result<()> {
    header();
    measure(
        &format!("{lib}/empty"),
        init,
        crate::shared::page(|_| div().size_full()),
    )?;
    for (name, fixed) in [("chart", false), ("chart_static", true)] {
        measure(&format!("{lib}/{name}"), init, new(fixed))?;
    }
    Ok(())
}
