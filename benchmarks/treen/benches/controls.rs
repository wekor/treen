//! Elapsed time for steady-state GPUI redraws without text shaping or a GPU backend.

use gpui::{
    AppContext, Axis, Context, HeadlessAppContext, InteractiveElement, IntoElement, NoopTextSystem, ParentElement,
    Render, Result, StatefulInteractiveElement, Styled, Window, div, px, size,
};
use std::{hint::black_box, rc::Rc, sync::Arc, time::Instant};
use treen_base::{OnToggle, Pressable, RadioOption, checkbox, radio_group, switch, tab_list};

const SIDE: usize = 10;
const WARMUP: usize = 30;
const FRAMES: usize = 500;

#[derive(Clone, Copy, Debug)]
enum Scene {
    Buttons,
    Toggles,
    Radios,
    Tabs,
}

impl Render for Scene {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut grid = div().flex().flex_col();
        for row in 0..SIDE {
            let line = match self {
                Self::Buttons => div().id(("row", row)).flex().children((0..SIDE).map(|col| {
                    Pressable::new(("button", col)).size(px(32.)).on_click(move |_, _, _| {
                        black_box((row, col));
                    })
                })),
                Self::Toggles => div().id(("row", row)).flex().children((0..SIDE).map(|col| {
                    let change: OnToggle = Rc::new(move |value, _, _| {
                        black_box((row, col, *value));
                    });
                    let checked = row % 2 == 0;
                    if col % 2 == 0 {
                        checkbox(("checkbox", col), checked, false, Some(change))
                    } else {
                        switch(("switch", col), checked, Some(change))
                    }
                    .size(px(32.))
                })),
                Self::Radios => {
                    let choices: [_; SIDE] = std::array::from_fn(|col| RadioOption {
                        id: ("radio", col).into(),
                        checked: row == col,
                        disabled: false,
                        on_select: Some(Rc::new(move |value, _, _| {
                            black_box((row, col, *value));
                        })),
                    });
                    let (group, radios) = radio_group(
                        ("group", row).into(),
                        Axis::Horizontal,
                        &choices,
                        |choice| choice,
                        window,
                        cx,
                    );
                    group.flex().children(radios.map(|radio| radio.size(px(32.))))
                }
                Self::Tabs => {
                    let (list, tabs) = tab_list(("tabs", row).into(), Some(row), &[false; SIDE], |d| *d, window, cx);
                    list.flex().children(tabs.enumerate().map(|(col, tab)| {
                        tab.size(px(32.)).on_click(move |_, _, _| {
                            black_box((row, col));
                        })
                    }))
                }
            };
            grid = grid.child(line);
        }
        grid
    }
}

fn main() -> Result<()> {
    for scene in [Scene::Buttons, Scene::Toggles, Scene::Radios, Scene::Tabs] {
        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        let view = app.open_window(size(px(640.), px(480.)), |_, cx| cx.new(|_| scene))?;
        let mut draw = || {
            app.update_window(view.into(), |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            })
        };
        for _ in 0..WARMUP {
            draw()?;
        }
        let mut times = Vec::with_capacity(FRAMES);
        for _ in 0..FRAMES {
            let start = Instant::now();
            draw()?;
            times.push(start.elapsed());
        }
        times.sort_unstable();
        println!(
            "{scene:?} ({} controls, {FRAMES} frames) p50 {:?}, p95 {:?}",
            SIDE * SIDE,
            times[FRAMES / 2],
            times[FRAMES * 95 / 100],
        );
    }
    Ok(())
}
