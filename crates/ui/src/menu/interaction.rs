//! Connect Base's menu transitions to GPUI, lazy content and command dispatch.

use gpui::*;
use treen_base::{LayoutDirection, MenuArrow, MenuEffect, PopupAction, Step};

use super::{PopupMenu, item::Command};

impl PopupMenu {
    pub(super) fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        if self.state_mut().step(step) == MenuEffect::Redraw {
            cx.notify();
        }
    }

    pub(super) fn type_to_select(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let effect = self.state_mut().type_to_select(event, window, cx);
        self.apply(effect, None, window, cx);
    }

    pub(super) fn command(&mut self, action: &PopupAction, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(action, PopupAction::Open) {
            cx.propagate();
            return;
        }
        let effect = self.state_mut().command(*action);
        self.apply(effect, None, window, cx);
    }

    pub(super) fn arrow(&mut self, arrow: &MenuArrow, window: &mut Window, cx: &mut Context<Self>) {
        let effect = self.state_mut().arrow(*arrow, LayoutDirection::global(cx));
        self.apply(effect, None, window, cx);
    }

    pub(super) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state_mut().dismiss(window, cx) {
            cx.emit(DismissEvent);
        }
    }

    pub(super) fn apply(
        &mut self,
        effect: MenuEffect,
        event: Option<&ClickEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match effect {
            MenuEffect::None => {}
            MenuEffect::Redraw => cx.notify(),
            MenuEffect::Dismiss => self.dismiss(window, cx),
            MenuEffect::Traverse { backwards } => {
                self.dismiss(window, cx);
                crate::surface::traverse(backwards, window, cx);
            }
            MenuEffect::Open { depth, index, enter } => {
                self.state_mut().open_submenu_from(depth, index, enter, |panel, focus| {
                    let sub = panel.submenu(index).expect("the requested row is a submenu");
                    Self::build_panel(focus, window, cx, sub.build.as_ref()).state
                });
                cx.notify();
            }
            MenuEffect::Invoke { depth, index } => {
                let command = self
                    .state_mut()
                    .panel_mut(depth)
                    .and_then(|panel| panel.take_command(index));
                // Restore the target before dispatch so a dialog opened by the command keeps focus.
                self.dismiss(window, cx);
                match command {
                    Some(Command::Click(f)) => f(event.unwrap_or(&ClickEvent::default()), window, cx),
                    Some(Command::Action(action)) => window.dispatch_action(action, cx),
                    None => {}
                }
            }
            MenuEffect::Wait(delay) => {
                let timer = cx.background_executor().timer(delay);
                self.state_mut().track_hover(cx.spawn_in(window, async move |this, cx| {
                    timer.await;
                    _ = this.update_in(cx, |this, window, cx| {
                        let effect = this.state_mut().hover_elapsed(window.mouse_position());
                        this.apply(effect, None, window, cx);
                    });
                }));
                cx.notify();
            }
        }
    }
}
