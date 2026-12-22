use gpui::{prelude::FluentBuilder as _, *};
use harness::{Host, LINKS, Scene};
use treen_ui::Link;

pub fn new(active: bool) -> Box<dyn Scene> {
    Box::new(Links(active))
}

struct Links(bool);

impl Scene for Links {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_2()
            .children((0..LINKS).map(|i| {
                Link::new(("link", i)).label(format!("Link {i}")).when(self.0, |link| {
                    link.on_click(|_, _, cx| cx.open_url("https://example.invalid"))
                })
            }))
            .into_any_element()
    }
}
