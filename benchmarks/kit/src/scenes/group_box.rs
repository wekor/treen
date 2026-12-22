use gpui::*;
use gpui_kit::component::{checkbox::Checkbox, group_box::GroupBox};
use harness::{GROUP_BOX_ITEMS, GROUP_BOXES, Host, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(GroupBoxes)
}

struct GroupBoxes;

impl Scene for GroupBoxes {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .gap_4()
            .p_4()
            .children((0..GROUP_BOXES).map(|i| {
                GroupBox::new()
                    .id(("group", i))
                    .title(SharedString::from(format!("Group {i}")))
                    .w(px(160.))
                    .children((0..GROUP_BOX_ITEMS).map(|j| {
                        Checkbox::new(("item", j))
                            .label(format!("Item {j}"))
                            .checked((i + j + frame).is_multiple_of(2))
                    }))
            }))
            .into_any_element()
    }
}
