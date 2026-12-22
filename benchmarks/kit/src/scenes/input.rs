use gpui::*;
use gpui_kit::component::input::{Input, InputState};
use harness::{After, Host, INPUT_CHARS, INPUTS, Scene};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    let inputs = (0..INPUTS)
        .map(|i| {
            let value = if i == 0 { long_text() } else { format!("Value {i}") };
            cx.new(|cx| InputState::new(window, cx).default_value(value))
        })
        .collect();
    Box::new(Inputs { inputs })
}

/// `INPUT_CHARS` characters of repeating words for input 0.
fn long_text() -> String {
    "Value 0 lorem ipsum dolor sit amet "
        .chars()
        .cycle()
        .take(INPUT_CHARS)
        .collect()
}

struct Inputs {
    inputs: Vec<Entity<InputState>>,
}

impl Scene for Inputs {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let rows = self.inputs.chunks(4).map(|row| {
            div()
                .flex()
                .gap_2()
                .children(row.iter().map(|input| div().flex_1().child(Input::new(input))))
        });
        div().flex().flex_col().gap_2().p_4().children(rows).into_any_element()
    }

    fn setup(&mut self, window: &mut Window, cx: &mut Context<Host>) -> After {
        self.inputs[0].update(cx, |input, cx| input.focus(window, cx));
        harness::key("cmd-down")
    }

    fn step(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        harness::typing(frame)
    }

    /// The dispatched key redraws the window; a page redraw on top would draw twice per frame.
    fn redraw(&self) -> bool {
        false
    }
}
