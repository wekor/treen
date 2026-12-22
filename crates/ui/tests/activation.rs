//! The same press sequence through each control's public builders.

use gpui::{
    AnyElement, Context, IntoElement, Modifiers, MouseButton, Render, TestAppContext, VisualTestContext, Window,
    WindowOptions, point, px,
};
use treen_ui::{
    Button, Checkbox, Collapsible, Radio, RadioGroup, Sidebar, SidebarItem, Stepper, StepperItem, Switch, Tab, TabBar,
};

struct Host {
    build: fn(bool, &mut Context<Self>) -> AnyElement,
    disabled: bool,
    activations: usize,
}

impl Host {
    fn activate<E>(&mut self, _: &E, _: &mut Window, _: &mut Context<Self>) {
        self.activations += 1;
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.build)(self.disabled, cx)
    }
}

#[track_caller]
fn check_activation(build: fn(bool, &mut Context<Host>) -> AnyElement) {
    let app = TestAppContext::single();
    let root = treen_ui::init(move |_, _| Host {
        build,
        disabled: false,
        activations: 0,
    });
    let window = app.update(|cx| cx.open_window(WindowOptions::default(), root));
    let window = app.foreground_executor().block_test(window).unwrap();
    let view = app.read(|cx| window.read(cx).unwrap().content().clone());
    let mut cx = VisualTestContext::from_window(window.into(), &app);
    cx.update(|w, cx| w.draw(cx).clear(cx));

    let at = point(px(14.), px(14.));
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    for disabled in [true, false] {
        cx.update(|w, cx| {
            view.update(cx, |host, cx| {
                host.disabled = disabled;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
    }
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    assert_eq!(
        cx.update(|_, cx| view.read(cx).activations),
        0,
        "interrupted click fired"
    );
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(
        cx.update(|_, cx| view.read(cx).activations),
        1,
        "next click must fire once"
    );
}

#[test]
fn disabling_a_disclosure_cancels_a_pending_toggle() {
    check_activation(|off, cx| {
        Collapsible::new("details", "Details")
            .disabled(off)
            .on_open_change(cx.listener(Host::activate))
            .into_any_element()
    });
}

#[test]
fn disabling_or_loading_cancels_an_unfinished_button_press() {
    check_activation(|off, cx| {
        Button::new("save")
            .label("Save")
            .disabled(off)
            .on_click(cx.listener(Host::activate))
            .into_any_element()
    });
    check_activation(|busy, cx| {
        Button::new("save")
            .label("Save")
            .loading(busy)
            .on_click(cx.listener(Host::activate))
            .into_any_element()
    });
}

#[test]
fn disabling_a_choice_cancels_an_unfinished_press() {
    check_activation(|off, cx| {
        Checkbox::new("check")
            .label("Check")
            .disabled(off)
            .on_change(cx.listener(Host::activate))
            .into_any_element()
    });
    check_activation(|off, cx| {
        Switch::new("toggle")
            .disabled(off)
            .on_change(cx.listener(Host::activate))
            .into_any_element()
    });
    fn radio(off: bool, cx: &mut Context<Host>) -> Radio {
        Radio::new("radio")
            .label("Radio")
            .disabled(off)
            .on_click(cx.listener(Host::activate))
    }
    check_activation(|off, cx| radio(off, cx).into_any_element());
    check_activation(|off, cx| RadioGroup::new("options").child(radio(off, cx)).into_any_element());
}

#[test]
fn disabling_a_destination_cancels_an_unfinished_press() {
    check_activation(|off, cx| {
        TabBar::new("tabs")
            .child(Tab::new().label("Page").disabled(off))
            .on_select(cx.listener(Host::activate))
            .into_any_element()
    });
    check_activation(|off, cx| {
        Sidebar::new("pages")
            .item(
                SidebarItem::new("page", "Page")
                    .disabled(off)
                    .on_click(cx.listener(Host::activate)),
            )
            .into_any_element()
    });
    check_activation(|off, cx| {
        Stepper::new("steps")
            .item(StepperItem::new().title("Start").disabled(off))
            .on_select(cx.listener(Host::activate))
            .into_any_element()
    });
}
