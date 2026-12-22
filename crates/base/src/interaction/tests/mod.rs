use crate::test_support::{accessibility_nodes, key_down, press, supports_action};
use crate::{Pressable, checkbox, switch};
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, KeyUpEvent, Modifiers, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window, div, point, px,
};
use std::rc::Rc;

mod pressable;
mod toggle;

#[derive(Default)]
struct Values {
    button: usize,
    check: Option<bool>,
    switch: bool,
    events: Vec<&'static str>,
    parent: usize,
    context_menus: usize,
}

struct Controls {
    values: Values,
    focus: FocusHandle,
    disabled: bool,
    observe_clicks: bool,
}

impl Render for Controls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let disabled = self.disabled;
        let checkbox = checkbox(
            "check",
            self.values.check == Some(true),
            self.values.check.is_none(),
            Some(Rc::new(cx.listener(|this, checked: &bool, _, cx| {
                this.values.check = Some(*checked);
                this.values.events.push("checkbox");
                cx.notify();
            }))),
        );
        let switch = switch(
            "switch",
            self.values.switch,
            Some(Rc::new(cx.listener(|this, on: &bool, _, cx| {
                this.values.switch = *on;
                this.values.events.push("switch");
                cx.notify();
            }))),
        );
        let observe = |control: Pressable| {
            if self.observe_clicks {
                control.on_click(cx.listener(|this, _, _, _| this.values.events.push("click")))
            } else {
                control
            }
        };
        div()
            .id("row")
            .flex()
            .tab_group()
            .on_click(cx.listener(|this, _, _, _| this.values.parent += 1))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, _| this.values.context_menus += 1),
            )
            .child(
                Pressable::new("button")
                    .accessibility_label("Submit")
                    .a11y_synthetic_children(move |tree| {
                        assert_eq!(tree.parent_node().is_disabled(), disabled);
                        tree.parent_node().set_description("Submit the form");
                    })
                    .size(px(40.))
                    .track_focus(&self.focus)
                    .on_click(cx.listener(|this, _, _, _| this.values.button += 1))
                    .disabled(self.disabled),
            )
            .child(
                observe(checkbox)
                    .accessibility_label("Select all")
                    .size(px(40.))
                    .disabled(self.disabled),
            )
            .child(
                observe(switch)
                    .accessibility_label("Sync")
                    .size(px(40.))
                    .disabled(self.disabled),
            )
    }
}

fn setup(app: &mut TestAppContext, disabled: bool) -> (gpui::Entity<Controls>, &mut VisualTestContext) {
    let (view, cx) = app.add_window_view(|_, cx| Controls {
        values: Values::default(),
        focus: cx.focus_handle(),
        disabled,
        observe_clicks: false,
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    (view, cx)
}

fn temporarily_disable(view: &gpui::Entity<Controls>, cx: &mut VisualTestContext) {
    for disabled in [true, false] {
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                s.disabled = disabled;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
    }
}

fn focus_button(view: &gpui::Entity<Controls>, cx: &mut VisualTestContext) {
    cx.update(|w, cx| {
        view.read(cx).focus.clone().focus(w, cx);
        w.draw(cx).clear(cx);
    });
}
