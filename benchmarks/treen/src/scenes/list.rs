use gpui::*;
use harness::{After, Host, LIST_ROWS, ROW_HEIGHT, Scene};
use treen_ui::{Button, Icon, IconName, Sizable, VirtualList};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(List {
        list: VirtualList::uniform(),
    })
}

const ICONS: [IconName; 5] = [
    IconName::Bell,
    IconName::Calendar,
    IconName::Copy,
    IconName::Search,
    IconName::Star,
];

struct List {
    list: VirtualList,
}

impl Scene for List {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        treen_ui::virtual_list("rows", LIST_ROWS, &self.list, |i, _, _| {
            div()
                .id(("row", i))
                .h(px(ROW_HEIGHT))
                .w_full()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .child(Icon::new(ICONS[i % ICONS.len()]))
                .child(div().w(px(160.)).child(format!("Row {i}")))
                .child(div().flex_1().child(format!("Secondary text for item {i}")))
                .child(Button::new(("open", i)).small().label("Open"))
        })
        .into_any_element()
    }

    fn setup(&mut self, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        harness::hover(harness::content_center())
    }

    fn step(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        harness::scroll()
    }

    fn redraw(&self) -> bool {
        false
    }
}
