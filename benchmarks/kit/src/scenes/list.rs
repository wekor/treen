use std::rc::Rc;

use gpui::*;
use gpui_kit::component::{
    Icon, IconName, Sizable, VirtualListScrollHandle, button::Button, scroll::ScrollableElement as _, v_virtual_list,
};
use harness::{After, Host, LIST_ROWS, ROW_HEIGHT, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(List {
        list: VirtualListScrollHandle::new(),
        sizes: Rc::new(vec![size(px(harness::WIDTH), px(ROW_HEIGHT)); LIST_ROWS]),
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
    list: VirtualListScrollHandle,
    /// Kit's virtual list takes every row's size up front.
    sizes: Rc<Vec<Size<Pixels>>>,
}

impl Scene for List {
    fn render(&mut self, _frame: usize, _window: &mut Window, cx: &mut Context<Host>) -> AnyElement {
        let rows = v_virtual_list(cx.entity(), "rows", self.sizes.clone(), |_, range, _, _| {
            range
                .map(|i| {
                    div()
                        .id(("row", i))
                        .h(px(ROW_HEIGHT))
                        .w_full()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_3()
                        .child(Icon::new(ICONS[i % ICONS.len()].clone()))
                        .child(div().w(px(160.)).child(format!("Row {i}")))
                        .child(div().flex_1().child(format!("Secondary text for item {i}")))
                        .child(Button::new(("open", i)).small().label("Open"))
                })
                .collect::<Vec<_>>()
        });
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .child(rows.track_scroll(&self.list).size_full())
            .vertical_scrollbar(&self.list)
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
