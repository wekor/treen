use super::{Benchmark, Case, LABELS, Page};
use crate::{FRAMES, WARMUP};
use gpui::*;
use serde_json::json;
use std::{sync::Arc, time::Duration};

#[cfg(feature = "memory")]
use crate::memory::stats;
#[cfg(not(feature = "memory"))]
use {crate::cpu_ns, std::time::Instant};

#[cfg(not(feature = "memory"))]
use crate::footprint;

#[cfg(not(feature = "memory"))]
fn elapsed(start: Option<u128>, end: Option<u128>) -> Option<u128> {
    Some(end? - start?)
}

impl Case {
    fn input(self, i: usize, w: &mut Window, cx: &mut App) {
        match self {
            Self::Click => {
                // Alternate between the first two labels in the segmented toolbar.
                let position = point(px(if i.is_multiple_of(2) { 38. } else { 118. }), px(32.));
                w.simulate_mouse_move(position, cx);
                w.dispatch_event(
                    PlatformInput::MouseDown(MouseDownEvent {
                        position,
                        button: MouseButton::Left,
                        click_count: 1,
                        ..Default::default()
                    }),
                    cx,
                );
                w.dispatch_event(
                    PlatformInput::MouseUp(MouseUpEvent {
                        position,
                        button: MouseButton::Left,
                        click_count: 1,
                        ..Default::default()
                    }),
                    cx,
                );
            }
            Self::Keyboard => {
                let key = if i.is_multiple_of(2) { "enter" } else { "right" };
                let keystroke = Keystroke::parse(key).unwrap();
                w.dispatch_keystroke(keystroke.clone(), cx);
                w.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
            }
            _ => {}
        }
    }
}

impl Benchmark {
    pub(super) fn headless<V: Render + 'static>(
        self,
        assets: impl AssetSource,
        root: impl FnOnce(Page, &mut Window, &mut App) -> Entity<V>,
        page: Page,
        width: f32,
        aligned: bool,
    ) -> Result<()> {
        let frame = page.frame.clone();
        let active = page.active.clone();
        let case = page.case;
        let mut app = HeadlessAppContext::with_asset_source(gpui_platform::bench_text_system(), Arc::new(assets));
        #[cfg(not(feature = "memory"))]
        let start = cpu_ns();
        #[cfg(feature = "memory")]
        let start = stats();
        app.update(self.init);
        let win = app
            .open_window(size(px(width), px(168.)), |w, cx| root(page, w, cx))?
            .into();
        app.simulate_window_scale_factor_change(win, 2.);
        let draw = |app: &mut HeadlessAppContext, index| -> Result<usize> {
            app.advance_clock(Duration::from_micros(16_667));
            app.update_window(win, |_, w, cx| {
                w.simulate_next_frame(cx);
                if let Some(i) = index
                    && i > 0
                {
                    case.input(i, w, cx);
                }
                frame.set(index);
                w.refresh();
                w.draw(cx).clear(cx);
                w.rendered_scene().monochrome_sprites.len()
            })
        };
        let clear = |app: &mut HeadlessAppContext| -> Result<()> {
            // Allow both GPUI frame buffers and pending notifications to retire.
            for _ in 0..5 {
                assert_eq!(draw(app, None)?, 0);
                app.run_until_parked();
            }
            Ok(())
        };
        clear(&mut app)?;
        #[cfg(not(feature = "memory"))]
        let ready = cpu_ns();
        if aligned {
            crate::resolve_system_font(&mut app);
        }
        #[cfg(not(feature = "memory"))]
        let empty = cpu_ns();
        #[cfg(feature = "memory")]
        let empty = stats();
        let glyphs = draw(&mut app, Some(0))?;
        #[cfg(not(feature = "memory"))]
        let (first, first_phys) = (cpu_ns(), footprint());
        #[cfg(feature = "memory")]
        let first = stats();
        assert!(glyphs > 0);
        if matches!(case, Case::Keyboard) {
            // Kit registers the selected tab stop for the next frame.
            draw(&mut app, Some(0))?;
            app.update_window(win, |_, w, cx| w.focus_next(cx))?;
        }
        let step = |app: &mut HeadlessAppContext, i| -> Result<()> {
            assert!(draw(app, Some(i))? > 0);
            match case {
                Case::Click => assert_eq!(active.get(), i % 2, "click {i}"),
                Case::Keyboard => assert_eq!(active.get(), i / 2 % LABELS.len(), "key {i}"),
                _ => {}
            }
            Ok(())
        };
        for i in 1..=WARMUP {
            step(&mut app, i)?;
        }

        #[cfg(not(feature = "memory"))]
        let result = {
            let mut times = [0; FRAMES];
            let begin = cpu_ns();
            for (i, t) in times.iter_mut().enumerate() {
                let now = Instant::now();
                step(&mut app, WARMUP + i + 1)?;
                *t = now.elapsed().as_nanos();
            }
            let total = elapsed(begin, cpu_ns());
            let steady_phys = footprint();
            times.sort_unstable();
            let mut mounts = [None; 9];
            for sample in &mut mounts {
                clear(&mut app)?;
                let before = cpu_ns();
                assert_eq!(draw(&mut app, Some(0))?, glyphs);
                *sample = elapsed(before, cpu_ns());
            }
            mounts.sort_unstable();
            json!({
                "library": self.library, "glyphs": glyphs, "aligned": aligned,
                "setup_ns": elapsed(start, ready), "prepare_ns": elapsed(ready, empty),
                "first_ns": elapsed(empty, first), "startup_ns": elapsed(start, first),
                "cpu_mean_ns": total.map(|ns| ns / FRAMES as u128),
                "elapsed_p50_ns": times[FRAMES / 2 - 1], "elapsed_p95_ns": times[FRAMES * 95 / 100 - 1],
                "remount_ns": mounts[mounts.len()/2],
                "first_phys_bytes": first_phys, "steady_phys_bytes": steady_phys,
            })
        };
        #[cfg(feature = "memory")]
        let result = {
            let begin = stats();
            for i in 1..=FRAMES {
                step(&mut app, WARMUP + i)?;
            }
            let end = stats();
            clear(&mut app)?;
            // A slow draw can grow GPUI's timing histograms even on an empty page.
            // Drop each snapshot before sampling the live heap and retain all runs.
            let draw_bins = |app: &mut HeadlessAppContext| {
                app.update_window(win, |_, w, _| {
                    w.frame_duration_snapshot().draw_duration_histogram.distinct_values()
                })
            };
            let removed_bins = draw_bins(&mut app)?;
            let removed = stats().live_bytes();
            let mut remount = |cycles| -> Result<(usize, i64)> {
                for _ in 0..cycles {
                    assert_eq!(draw(&mut app, Some(0))?, glyphs);
                    clear(&mut app)?;
                }
                Ok((draw_bins(&mut app)?, stats().live_bytes() - removed))
            };
            let (bins16, growth16) = remount(16)?;
            let (bins128, growth128) = remount(128 - 16)?;
            json!({
                "library": self.library, "glyphs": glyphs, "aligned": aligned,
                "startup_bytes": first.allocated_bytes - start.allocated_bytes,
                "startup_live_bytes": first.live_bytes() - start.live_bytes(),
                "first_bytes": first.allocated_bytes - empty.allocated_bytes,
                "first_allocs": first.allocations - empty.allocations,
                "first_live_bytes": first.live_bytes() - empty.live_bytes(),
                "allocs_mean": (end.allocations - begin.allocations) as f64 / FRAMES as f64,
                "bytes_mean": (end.allocated_bytes - begin.allocated_bytes) as f64 / FRAMES as f64,
                "live_bytes": end.live_bytes() - removed, "growth_bytes": end.live_bytes() - begin.live_bytes(),
                "removed_bytes": removed - empty.live_bytes(), "remount16_bytes": growth16, "remount128_bytes": growth128,
                "removed_bins": removed_bins, "remount16_bins": bins16, "remount128_bins": bins128,
            })
        };
        println!("{result}");
        Ok(())
    }

    #[cfg(not(feature = "memory"))]
    pub(super) fn native<V: Render + 'static>(
        self,
        assets: impl AssetSource,
        root: impl FnOnce(Page, &mut Window, &mut App) -> Entity<V> + 'static,
        page: Page,
        width: f32,
    ) {
        page.frame.set(Some(0));
        gpui_platform::application().with_assets(assets).run(move |cx| {
            let start = cpu_ns();
            let now = Instant::now();
            (self.init)(cx);
            let mut options = crate::window_options(cx);
            options.focus = false;
            options.show = false;
            let bounds = Bounds::centered(options.display_id, size(px(width), px(320.)), cx);
            options.window_bounds = Some(WindowBounds::Windowed(bounds));
            let task = cx.open_window(options, move |w, cx| root(page, w, cx));
            cx.spawn(async move |cx| {
                let win = task.await.unwrap();
                let wall = now.elapsed().as_nanos();
                let cpu = elapsed(start, cpu_ns());
                let phys = footprint();
                cx.update_window(win.into(), |_, w, _| {
                    let glyphs = w.rendered_scene().monochrome_sprites.len();
                    assert!(glyphs > 0);
                    println!(
                        "{}",
                        json!({
                            "library": self.library, "glyphs": glyphs, "scale": w.scale_factor(),
                            "open_ns": wall, "open_cpu_ns": cpu, "open_phys_bytes": phys,
                        })
                    );
                })
                .unwrap();
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    }
}
