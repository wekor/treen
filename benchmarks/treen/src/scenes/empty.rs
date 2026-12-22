use gpui::*;
use harness::{EMPTIES, Host, Scene};
use treen_ui::{Empty, IconName};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Empties)
}

struct Empties;

impl Scene for Empties {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_2()
            .children((0..EMPTIES).map(|i| {
                div().w(px(280.)).child(
                    Empty::new(format!("No results {i}"))
                        .id(("empty", i))
                        .icon(IconName::Inbox)
                        .description("Nothing matches this filter yet."),
                )
            }))
            .into_any_element()
    }
}
