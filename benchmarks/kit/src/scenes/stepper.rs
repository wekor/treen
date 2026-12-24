use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_kit::component::stepper::{Stepper, StepperItem};
use harness::{Host, STEPPERS, STEPS, Scene};

pub fn new(name: &str) -> Box<dyn Scene> {
    Box::new(Steppers {
        vertical: name != "stepper" && name != "stepper_click",
        click: name.ends_with("_click"),
    })
}

struct Steppers {
    vertical: bool,
    click: bool,
}

impl Scene for Steppers {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .children((0..STEPPERS).map(|k| {
                // Kit's step has no title setter; its label is a child.
                Stepper::new(("steps", k))
                    .when(self.vertical, |s| s.vertical())
                    .items((0..STEPS).map(|j| StepperItem::new().child(format!("Step {j}"))))
                    .selected_index((k + frame) % STEPS)
                    .when(self.click, |s| s.on_click(|_, _, _| {}))
            }))
            .into_any_element()
    }
}
