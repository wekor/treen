use gpui::*;
use gpui_kit::component::separator::Separator;
use harness::{Host, SEPARATORS, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Separators)
}

struct Separators;

impl Scene for Separators {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .children((0..SEPARATORS).flat_map(|i| {
                [
                    div().child(format!("Row {i}")).into_any_element(),
                    Separator::horizontal().into_any_element(),
                ]
            }))
            .into_any_element()
    }
}
