use gpui::*;
use gpui_kit::component::stepper::{Stepper, StepperItem};
use harness::{Host, STEPPERS, STEPS, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Steppers)
}

struct Steppers;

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
                    .items((0..STEPS).map(|j| StepperItem::new().child(format!("Step {j}"))))
                    .selected_index((k + frame) % STEPS)
            }))
            .into_any_element()
    }
}
