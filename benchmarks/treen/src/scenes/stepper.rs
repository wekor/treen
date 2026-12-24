use gpui::prelude::FluentBuilder as _;
use gpui::*;
use harness::{Host, STEPPERS, STEPS, Scene};
use treen_ui::{Stepper, StepperItem};

pub fn new(name: &str) -> Box<dyn Scene> {
    Box::new(Steppers {
        vertical: name != "stepper" && name != "stepper_click",
        click: name.ends_with("_click"),
        detail: name == "stepper_detail",
    })
}

struct Steppers {
    vertical: bool,
    click: bool,
    detail: bool,
}

impl Scene for Steppers {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let detail = self.detail;
        div()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .children((0..STEPPERS).map(|k| {
                Stepper::new(("steps", k))
                    .when(self.vertical, |s| s.axis(Axis::Vertical))
                    .items((0..STEPS).map(|j| {
                        StepperItem::new().title(format!("Step {j}")).when(detail, |item| {
                            item.description(format!("Details of step {j} in stepper {k}"))
                                .child(format!("Note {j}"))
                        })
                    }))
                    .selected_index((k + frame) % STEPS)
                    .when(self.click, |s| s.on_select(|_, _, _| {}))
            }))
            .into_any_element()
    }
}
