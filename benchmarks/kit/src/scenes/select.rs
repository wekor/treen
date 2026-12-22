use gpui::*;
use gpui_kit::component::select::{Select, SelectState};
use harness::{After, Host, SELECT_ITEMS, Scene};

pub fn new(window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    let items: Vec<SharedString> = (0..SELECT_ITEMS).map(|i| format!("Item {i}").into()).collect();
    let state = cx.new(|cx| SelectState::new(items, None, window, cx));
    Box::new(Picker { state })
}

struct Picker {
    state: Entity<SelectState<Vec<SharedString>>>,
}

impl Scene for Picker {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .p_4()
            .child(div().w(px(240.)).child(Select::new(&self.state)))
            .into_any_element()
    }

    /// Neither library opens the menu from code, so click the trigger.
    fn setup(&mut self, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        Some(Box::new(|window, cx| {
            let position = point(px(100.), px(32.));
            let (button, modifiers) = (MouseButton::Left, Modifiers::default());
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    button,
                    position,
                    modifiers,
                    click_count: 1,
                    first_mouse: false,
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    button,
                    position,
                    modifiers,
                    click_count: 1,
                }),
                cx,
            );
        }))
    }

    fn step(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        harness::key("down")
    }

    fn redraw(&self) -> bool {
        false
    }
}
