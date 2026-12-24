//! A common viewport for both uniform and measured lists.

mod position;
mod viewport;

use crate::VirtualList;
use gpui::{
    Bounds, Context, Entity, InteractiveElement, IntoElement, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window, canvas, div, px,
};

#[derive(Default)]
struct Rows {
    list: VirtualList,
    count: usize,
    width: f32,
    rendered: Vec<usize>,
    placed: Vec<(usize, Pixels)>,
    clicked: Option<usize>,
    heights: Vec<f32>,
}

impl Rows {
    fn new(list: VirtualList, count: usize) -> Self {
        Self {
            list,
            count,
            width: 200.,
            ..Default::default()
        }
    }

    fn mount(self, app: &mut TestAppContext) -> (Entity<Self>, &mut VisualTestContext) {
        app.add_window_view(|_, _| self)
    }
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.rendered.clear();
        self.placed.clear();
        self.list
            .render(
                "rows",
                self.count,
                cx.processor(|this, ix, _, cx| {
                    this.rendered.push(ix);
                    let height = this.heights.get(ix).copied().unwrap_or(50.);
                    div()
                        .id(("row", ix))
                        .w_full()
                        .h(px(height))
                        .child(
                            canvas(
                                cx.processor(move |s, bounds: Bounds<Pixels>, _, _| s.placed.push((ix, bounds.top()))),
                                |_, _, _, _| {},
                            )
                            .size_full(),
                        )
                        .on_click(cx.listener(move |s, _, _, _| s.clicked = Some(ix)))
                }),
            )
            .w(px(self.width))
            .h(px(140.))
    }
}
