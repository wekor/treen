use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_kit::component::{button::Button, popover::Popover};
use harness::{Host, POPOVERS, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Popovers)
}

struct Popovers;

impl Scene for Popovers {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .p_4()
            .flex()
            .flex_wrap()
            .gap_2()
            .children((0..POPOVERS).map(|i| {
                Popover::new(("popover", i))
                    .trigger(Button::new(("open", i)).label(format!("Open {i}")))
                    // Popover 0 is held open from the start through the controlled `open` flag.
                    .when(i == 0, |popover| popover.open(true))
                    .content(move |_, _, _| {
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("Popover {i}")))
                            .child("Three batches are waiting for review.")
                            .child("The oldest one was uploaded yesterday.")
                            .child("Reviewers are notified when a batch changes.")
                    })
            }))
            .into_any_element()
    }
}
