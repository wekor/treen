use gpui::*;
use gpui_kit::component::input::{InputState, NumberInput};
use harness::{After, Host, NUMBER_INPUTS, Scene};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    let inputs = (0..NUMBER_INPUTS)
        .map(|i| cx.new(|cx| InputState::new(window, cx).default_value(i.to_string()).step(1.)))
        .collect();
    Box::new(Numbers { inputs })
}

struct Numbers {
    inputs: Vec<Entity<InputState>>,
}

impl Scene for Numbers {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let rows = self.inputs.chunks(5).map(|row| {
            div()
                .flex()
                .gap_2()
                .children(row.iter().map(|input| div().flex_1().child(NumberInput::new(input))))
        });
        div().flex().flex_col().gap_2().p_4().children(rows).into_any_element()
    }

    fn setup(&mut self, window: &mut Window, cx: &mut Context<Host>) -> After {
        self.inputs[0].update(cx, |input, cx| input.focus(window, cx));
        None
    }

    fn step(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        harness::key("up")
    }

    /// The dispatched key redraws the window; a page redraw on top would draw twice per frame.
    fn redraw(&self) -> bool {
        false
    }
}
