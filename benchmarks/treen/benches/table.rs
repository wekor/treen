//! Scrolling and keyboard navigation through a compact data table.

use gpui::*;
use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};
use treen_ui::table::{self, Column, DataTable};

const ROWS: usize = 10_000;
const COLUMNS: usize = 8;
const SCROLL_STEP: f32 = 24.;
const ROW_HEIGHT: f32 = 36.;
const WARMUP: usize = 120;
const FRAMES: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Wheel,
    Keyboard,
}

struct Page {
    table: Entity<DataTable<usize>>,
    activated: Option<usize>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(table::view(&self.table))
    }
}

fn run(input: Input) -> Result<()> {
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    app.update(|cx| {
        treen_theme::init(cx);
        treen_base::bind_keys(cx);
    });
    let last = Rc::new(Cell::new(0));
    let window = app.open_window(size(px(1200.), px(800.)), |_, cx| {
        cx.new(|cx: &mut Context<Page>| {
            let columns = (0..COLUMNS)
                .map(|col| {
                    let last = last.clone();
                    Column::new(format!("C{col}"), 120., move |&row: &usize, _| {
                        if col == 0 {
                            last.set(row.max(last.get()));
                        }
                        format!("R{row}C{col}").into_any_element()
                    })
                    .fixed()
                })
                .collect();
            let table = table::new(columns, ("No rows", None), cx);
            table::set_fit(&table, cx);
            table::set_compact(&table, cx);
            table::set_rows(&table, (0..ROWS).collect(), cx);
            if input == Input::Keyboard {
                table::on_row_click(&table, cx, |host, &value, _, _| host.activated = Some(value));
            }
            Page { table, activated: None }
        })
    })?;
    let page = window.root(&mut app)?;
    let position = point(px(600.), px(400.));
    app.update_window(window.into(), |_, w, cx| {
        w.draw(cx).clear(cx);
        match input {
            Input::Wheel => {
                w.dispatch_event(
                    MouseMoveEvent {
                        position,
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
            }
            Input::Keyboard => w.focus_next(cx),
        }
        w.draw(cx).clear(cx);
    })?;
    let key = Keystroke::parse("down").unwrap();
    let mut times = Vec::with_capacity(FRAMES);
    for frame in 0..WARMUP + FRAMES {
        let elapsed = app.update_window(window.into(), |_, w, cx| {
            let start = Instant::now();
            match input {
                Input::Wheel => {
                    w.dispatch_event(
                        ScrollEvent {
                            position,
                            delta: ScrollDelta::Pixels(point(px(0.), px(-SCROLL_STEP))),
                            source: ScrollSource::Pointer,
                            touch_phase: TouchPhase::Moved,
                            ..Default::default()
                        }
                        .to_platform_input(),
                        cx,
                    );
                }
                Input::Keyboard => {
                    w.dispatch_keystroke(key.clone(), cx);
                }
            }
            w.draw(cx).clear(cx);
            start.elapsed()
        })?;
        if frame >= WARMUP {
            times.push(elapsed);
        }
    }
    // Reject a run where input missed the table or never revealed a later row.
    match input {
        Input::Wheel => assert!(
            last.get() >= ((WARMUP + FRAMES) as f32 * SCROLL_STEP / ROW_HEIGHT) as usize,
            "wheel stopped at {}",
            last.get()
        ),
        Input::Keyboard => app.update_window(window.into(), |_, w, cx| {
            assert_eq!(page.read(cx).activated, None);
            w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
            assert_eq!(page.read(cx).activated, Some(WARMUP + FRAMES));
            assert!(last.get() >= WARMUP + FRAMES);
        })?,
    }
    times.sort_unstable();
    println!(
        "{input:?} ({FRAMES} frames) p50 {:?}, p95 {:?}",
        times[FRAMES / 2],
        times[FRAMES * 95 / 100]
    );
    Ok(())
}

fn main() -> Result<()> {
    run(Input::Wheel)?;
    run(Input::Keyboard)
}
