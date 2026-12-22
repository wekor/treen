use gpui::*;
use harness::{Host, ICONS, Scene};
use treen_ui::{Icon, IconName};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Icons)
}

const NAMES: [IconName; 10] = [
    IconName::Check,
    IconName::X,
    IconName::Search,
    IconName::Settings,
    IconName::Star,
    IconName::Bell,
    IconName::Calendar,
    IconName::Copy,
    IconName::Info,
    IconName::User,
];

struct Icons;

impl Scene for Icons {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .size_full()
            .overflow_hidden()
            .p_4()
            .flex()
            .flex_wrap()
            .content_start()
            .gap_2()
            .children((0..ICONS).map(|i| Icon::new(NAMES[i % NAMES.len()])))
            .into_any_element()
    }
}
