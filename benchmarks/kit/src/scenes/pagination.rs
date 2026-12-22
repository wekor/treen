use gpui::*;
use gpui_kit::component::pagination::Pagination;
use harness::{Host, PAGES, PAGINATIONS, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Paginations)
}

struct Paginations;

impl Scene for Paginations {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .children((0..PAGINATIONS).map(|k| {
                Pagination::new(("pages", k))
                    .current_page((k + frame) % PAGES + 1)
                    .total_pages(PAGES)
            }))
            .into_any_element()
    }
}
