use gpui::{prelude::FluentBuilder as _, *};
use gpui_kit::component::{
    form::{field, v_form},
    input::{Input, InputState},
};
use harness::{FIELDS, Host, Scene};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    let inputs = (0..FIELDS)
        .map(|i| cx.new(|cx| InputState::new(window, cx).default_value(format!("Value {i}"))))
        .collect();
    Box::new(Fields { inputs })
}

struct Fields {
    inputs: Vec<Entity<InputState>>,
}

impl Scene for Fields {
    fn render(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .p_4()
            .child(
                v_form()
                    .columns(2)
                    .children(self.inputs.iter().enumerate().map(|(i, input)| {
                        field()
                            .label(format!("Field {i}"))
                            .description("Shown to everyone on the team.")
                            .when((i + frame).is_multiple_of(2), |field| {
                                field.error("This value is required.")
                            })
                            .child(Input::new(input))
                    })),
            )
            .into_any_element()
    }
}
