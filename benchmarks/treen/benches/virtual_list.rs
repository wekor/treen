//! Time a command and one GPUI frame. Verify the resulting position outside the timer.

use gpui::*;
use std::{sync::Arc, time::Instant};
use treen_base::{VirtualList, table};

const HEIGHT: f32 = 600.;
const ROW: f32 = 50.;

#[derive(Clone, Copy, Debug)]
enum Layout {
    Uniform,
    Paged,
}

impl Layout {
    fn list(self) -> VirtualList {
        match self {
            Self::Uniform => VirtualList::uniform(),
            Self::Paged => VirtualList::measured(px(ROW)),
        }
    }

    fn header(self) -> f32 {
        match self {
            Self::Uniform => ROW,
            Self::Paged => 40.,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Open,
    Wheel,
    Offset,
    Center,
    Append,
    Follow,
    Resize,
}

struct Records {
    list: VirtualList,
    count: usize,
    header: f32,
    width: f32,
}

impl Render for Records {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.list
            .render(
                "rows",
                self.count + 1,
                cx.processor(|this, index, _, _| {
                    let height = if index == 0 { this.header } else { ROW };
                    table::row(("row", index), index)
                        .flex()
                        .w_full()
                        .h(px(height))
                        .children((0..6).map(|col| table::cell(("cell", col), col).flex_1().h_full()))
                }),
            )
            .w(px(self.width))
            .h_full()
    }
}

fn run(count: usize, layout: Layout, action: Action) -> Result<()> {
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    let mut list = layout.list();
    let header = layout.header();
    let handle = app.open_window(size(px(800.), px(HEIGHT)), |_, cx| {
        cx.new(|_| Records {
            list: list.clone(),
            count,
            header,
            width: 800.,
        })
    })?;
    let view = handle.root(&mut app)?;
    app.update_window(handle.into(), |_, window, cx| window.draw(cx).clear(cx))?;
    let mut max = px(count as f32 * ROW + header - HEIGHT);
    let (warmup, frames) = match action {
        Action::Open | Action::Resize | Action::Append | Action::Follow => (8, 80),
        _ => (30, 500),
    };
    let mut times = Vec::with_capacity(frames);
    for frame in 0..warmup + frames {
        let scroll = list.scroll();
        let offset = -scroll.offset().y;
        let start = Instant::now();
        let expected = app.update_window(handle.into(), |_, window, cx| {
            let expected = match action {
                Action::Open => {
                    list = layout.list();
                    view.update(cx, |v, _| v.list = list.clone());
                    Pixels::ZERO
                }
                Action::Wheel => {
                    let delta = px(if frame % 400 < 200 { -100. } else { 100. });
                    window.dispatch_event(
                        ScrollEvent {
                            position: point(px(100.), px(100.)),
                            delta: ScrollDelta::Pixels(point(px(0.), delta)),
                            ..Default::default()
                        }
                        .to_platform_input(),
                        cx,
                    );
                    offset - delta
                }
                Action::Offset => {
                    let y = max * (((frame * 173) % frames) as f32 / (frames - 1) as f32);
                    scroll.set_offset(point(px(0.), -y));
                    y
                }
                Action::Center => {
                    let index = 20 + (frame * 173) % (count - 40);
                    list.scroll_to_item(index, ScrollStrategy::Center);
                    px(header + (index - 1) as f32 * ROW + (ROW - HEIGHT) / 2.)
                }
                Action::Append | Action::Follow => {
                    view.update(cx, |v, _| v.count += 1);
                    max += px(ROW);
                    if matches!(action, Action::Follow) {
                        list.scroll_to_bottom();
                        max
                    } else {
                        Pixels::ZERO
                    }
                }
                Action::Resize => {
                    view.update(cx, |v, _| v.width = if frame % 2 == 0 { 550. } else { 800. });
                    Pixels::ZERO
                }
            };
            window.refresh();
            window.draw(cx).clear(cx);
            expected
        })?;
        if frame >= warmup {
            times.push(start.elapsed());
        }
        assert_eq!(list.scroll().max_offset().y, max);
        assert!(
            (list.scroll().offset().y + expected).abs() <= px(0.5),
            "{layout:?} {action:?} frame {frame}"
        );
    }
    times.sort_unstable();
    println!(
        "{layout:?} {action:?} {count} rows ({frames} frames) p50 {:?}, p95 {:?}",
        times[frames / 2],
        times[frames * 95 / 100]
    );
    Ok(())
}

fn main() -> Result<()> {
    for count in [1_000, 100_000] {
        for layout in [Layout::Uniform, Layout::Paged] {
            for action in [
                Action::Open,
                Action::Wheel,
                Action::Offset,
                Action::Center,
                Action::Append,
                Action::Follow,
                Action::Resize,
            ] {
                run(count, layout, action)?;
            }
        }
    }
    Ok(())
}
