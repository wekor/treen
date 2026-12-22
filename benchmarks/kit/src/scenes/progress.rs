use gpui::*;
use gpui_kit::component::progress::Progress;
use harness::{Host, PROGRESS_BARS, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Bars)
}

struct Bars;

impl Scene for Bars {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .children((0..PROGRESS_BARS).map(|i| {
                Progress::new(("progress", i))
                    .flex_none()
                    .value(((i * 7 + frame) % 101) as f32)
            }))
            .into_any_element()
    }
}
