use gpui::*;
use gpui_kit::component::{
    Icon, IconName, Sizable,
    button::Button,
    checkbox::Checkbox,
    input::{Input, InputState},
};
use harness::{After, FORM_ROWS, Host, ROW_HEIGHT, Scene};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Form::new(false, window, cx))
}

const ICONS: [IconName; 5] = [
    IconName::Bell,
    IconName::Calendar,
    IconName::Copy,
    IconName::Search,
    IconName::Star,
];

/// The form page; `typing` focuses input 0 and types into it instead of redrawing.
pub struct Form {
    inputs: Vec<Entity<InputState>>,
    typing: bool,
}

impl Form {
    pub fn new(typing: bool, window: &mut Window, cx: &mut Context<Host>) -> Self {
        let inputs = (0..FORM_ROWS)
            .map(|i| cx.new(|cx| InputState::new(window, cx).default_value(format!("Value {i}"))))
            .collect();
        Self { inputs, typing }
    }

    fn row(&self, i: usize) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .h(px(ROW_HEIGHT))
            .child(Icon::new(ICONS[i % ICONS.len()].clone()))
            .child(div().w(px(72.)).child(format!("Field {i}")))
            .child(Input::new(&self.inputs[i]).w(px(220.)))
            .child(
                Checkbox::new(("check", i))
                    .label("Enabled")
                    .checked(i.is_multiple_of(2)),
            )
            .child(Button::new(("apply", i)).small().icon(IconName::Check).label("Apply"))
    }
}

impl Scene for Form {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        let half = FORM_ROWS / 2;
        let column = |rows: std::ops::Range<usize>| div().flex().flex_col().gap_1().children(rows.map(|i| self.row(i)));
        div()
            .flex()
            .gap_6()
            .p_4()
            .child(column(0..half))
            .child(column(half..FORM_ROWS))
            .into_any_element()
    }

    fn setup(&mut self, window: &mut Window, cx: &mut Context<Host>) -> After {
        if self.typing {
            self.inputs[0].update(cx, |input, cx| input.focus(window, cx));
        }
        None
    }

    fn step(&mut self, frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        if self.typing { harness::typing(frame) } else { None }
    }

    fn redraw(&self) -> bool {
        !self.typing
    }
}
