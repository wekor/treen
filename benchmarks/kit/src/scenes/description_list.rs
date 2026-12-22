use gpui::*;
use gpui_kit::component::description_list::DescriptionList;
use harness::{DESCRIPTION_ITEMS, DESCRIPTION_LISTS, Host, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Lists)
}

struct Lists;

impl Scene for Lists {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let list = || {
            (0..DESCRIPTION_ITEMS).fold(DescriptionList::horizontal().columns(2), |list, k| {
                list.item(format!("Label {k}"), format!("Value {k} / {}", frame % 100), 1)
            })
        };
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_col()
            .gap_4()
            .children((0..DESCRIPTION_LISTS).map(|_| div().flex_none().child(list())))
            .into_any_element()
    }
}
