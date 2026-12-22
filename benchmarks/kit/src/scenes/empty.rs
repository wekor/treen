use gpui::*;
use gpui_kit::component::{
    Icon, IconName,
    empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle},
};
use harness::{EMPTIES, Host, Scene};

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
                    Empty::new().header(
                        EmptyHeader::new()
                            .media(
                                EmptyMedia::new()
                                    .with_variant(EmptyMediaVariant::Icon)
                                    .child(Icon::new(IconName::Inbox)),
                            )
                            .title(EmptyTitle::new().child(format!("No results {i}")))
                            .description(EmptyDescription::new().child("Nothing matches this filter yet.")),
                    ),
                )
            }))
            .into_any_element()
    }
}
