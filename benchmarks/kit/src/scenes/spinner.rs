use gpui::*;
use gpui_kit::component::spinner::Spinner;
use harness::{Host, SPINNERS, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Spinners)
}

struct Spinners;

impl Scene for Spinners {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_2()
            .children((0..SPINNERS).map(|i| div().id(("slot", i)).child(Spinner::new())))
            .into_any_element()
    }
}
