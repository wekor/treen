use gpui::*;
use gpui_kit::component::skeleton::Skeleton;
use harness::{Host, SKELETONS, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Skeletons)
}

struct Skeletons;

impl Scene for Skeletons {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_2()
            .children((0..SKELETONS).map(|_| Skeleton::new().w(px(120.)).h(px(16.))))
            .into_any_element()
    }
}
