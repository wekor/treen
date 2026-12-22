use gpui::*;
use gpui_kit::component::breadcrumb::{Breadcrumb, BreadcrumbItem};
use harness::{BREADCRUMB_ITEMS, BREADCRUMBS, Host, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Breadcrumbs)
}

struct Breadcrumbs;

impl Scene for Breadcrumbs {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .children((0..BREADCRUMBS).map(|k| {
                // Kit defaults the id to the call site; its docs ask for one per breadcrumb in a loop.
                Breadcrumb::new()
                    .id(("crumbs", k))
                    .children((0..BREADCRUMB_ITEMS).map(|j| BreadcrumbItem::new(format!("Level {j}"))))
            }))
            .into_any_element()
    }
}
