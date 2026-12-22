use gpui::*;
use gpui_kit::component::{
    button::Button,
    menu::{DropdownMenu as _, PopupMenuItem},
};
use harness::{After, Host, MENU_ITEMS, MENU_SEPARATOR_EVERY, Scene};

pub fn new(_window: &mut Window, _cx: &mut Context<Host>) -> Box<dyn Scene> {
    Box::new(Menu)
}

/// Kit caps a long menu at half the window (400 px here) and scrolls it; Treen needs the cap set.
const MAX_HEIGHT: f32 = 400.;

struct Menu;

impl Scene for Menu {
    fn render(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> AnyElement {
        div()
            .p_4()
            .flex()
            .child(
                Button::new("commands")
                    .label("Commands")
                    .dropdown_menu(|mut menu, _, _| {
                        for i in 0..MENU_ITEMS {
                            menu = menu.item(PopupMenuItem::new(format!("Command {i}")));
                            if (i + 1) % MENU_SEPARATOR_EVERY == 0 {
                                menu = menu.separator();
                            }
                        }
                        menu.max_h(px(MAX_HEIGHT))
                    }),
            )
            .into_any_element()
    }

    /// Neither library opens a dropdown menu from code, so click its trigger.
    fn setup(&mut self, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        click(point(px(40.), px(30.)))
    }

    fn step(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        harness::key("down")
    }

    fn redraw(&self) -> bool {
        false
    }
}

/// A left click at `position`: the trigger sits at the page's 16 px padding.
fn click(position: Point<Pixels>) -> After {
    Some(Box::new(move |window, cx| {
        let modifiers = Modifiers::default();
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers,
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers,
                click_count: 1,
            }),
            cx,
        );
    }))
}
