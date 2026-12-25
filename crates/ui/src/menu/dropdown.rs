use crate::ActiveTheme as _;
use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::Step;

use super::{MenuBuilder, PopupMenu, view::coming_in};
use crate::{Button, overlay::popup};

/// A button's menu, rebuilt from live page state each time it opens.
pub trait DropdownMenu: StatefulInteractiveElement + Into<Button> + 'static {
    /// Build a dropdown menu for this trigger.
    #[track_caller]
    fn dropdown_menu(
        mut self,
        f: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> DropdownMenuPopover<Self>
    where
        Self: Sized,
    {
        let id = self
            .interactivity()
            .element_id
            .clone()
            .unwrap_or_else(|| ElementId::CodeLocation(*std::panic::Location::caller()));
        DropdownMenuPopover {
            id: (id, "dropdown").into(),
            trigger: self,
            build: Rc::new(f),
            revision: 0,
        }
    }
}

impl DropdownMenu for Button {}

/// A button and the popup menu anchored to it.
#[derive(IntoElement)]
#[must_use]
pub struct DropdownMenuPopover<T: DropdownMenu> {
    pub(super) id: ElementId,
    trigger: T,
    build: Rc<MenuBuilder>,
    revision: usize,
}

impl<T: DropdownMenu> DropdownMenuPopover<T> {
    /// Dismiss stale items without replacing the trigger or losing keyboard focus.
    pub(crate) fn menu_revision(mut self, revision: usize) -> Self {
        self.revision = revision;
        self
    }
}

struct OpenMenu {
    menu: Entity<PopupMenu>,
    revision: usize,
    _dismissed: Subscription,
}

#[derive(Default)]
struct Dropdown {
    // Dropping a virtualized trigger also releases its menu and subscription.
    open: Option<OpenMenu>,
}

impl Dropdown {
    fn toggle(
        state: &Entity<Self>,
        trigger: &FocusHandle,
        build: &MenuBuilder,
        revision: usize,
        first: Option<Step>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(active) = &state.read(cx).open {
            let menu = active.menu.clone();
            menu.update(cx, |m, cx| m.dismiss(window, cx));
            return;
        }
        let menu = PopupMenu::build(window, cx, build);
        if menu.read(cx).is_empty() {
            return;
        }
        menu.update(cx, |m, cx| {
            if let Some(step) = first {
                m.step(step, cx);
            }
            m.state_mut().focus_from(Some(trigger), window, cx);
        });
        state.update(cx, |s, cx| {
            let dismissed = cx.subscribe(&menu, |s, source, _: &DismissEvent, cx| {
                if s.open.as_ref().is_some_and(|active| active.menu == source) {
                    s.open = None;
                    cx.notify();
                }
            });
            s.open = Some(OpenMenu {
                menu,
                revision,
                _dismissed: dismissed,
            });
            cx.notify();
        });
    }
}

impl<T: DropdownMenu> RenderOnce for DropdownMenuPopover<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Dropdown::default());
        let mut button = self.trigger.into();
        let focus = button.trigger_focus(window, cx).clone();
        let disabled = button.is_disabled();
        let active = match &state.read(cx).open {
            Some(open) if disabled || open.revision != self.revision => {
                let menu = open.menu.clone();
                menu.update(cx, |m, cx| m.dismiss(window, cx));
                None
            }
            Some(open) => Some(open.menu.clone()),
            None => None,
        };
        let open = active.is_some();
        let trigger = button.selected(open).aria_expanded(open).when(!disabled, |button| {
            let state = state.clone();
            let toggle = move |first, window: &mut Window, cx: &mut App| {
                Dropdown::toggle(&state, &focus, self.build.as_ref(), self.revision, first, window, cx);
                cx.stop_propagation();
            };
            let keyboard = toggle.clone();
            button
                .on_key_down(move |event, window, cx| {
                    if event.keystroke.modifiers.modified() || event.is_held {
                        return;
                    }
                    let step = match event.keystroke.key.as_str() {
                        "down" => Step::First,
                        "up" => Step::Last,
                        _ => return,
                    };
                    keyboard(Some(step), window, cx);
                })
                .on_click(move |event, window, cx| {
                    let first = matches!(event, ClickEvent::Keyboard(_)).then_some(Step::First);
                    toggle(first, window, cx);
                })
        });
        div()
            .when_some(active, |host, menu| {
                host.on_children_prepainted(move |children, window, cx| {
                    let Some(&bounds) = children.first() else { return };
                    let dismiss = menu.clone();
                    let min_width = menu.read(cx).minimum_width(0, window);
                    let panel = div()
                        .w(bounds.size.width.max(min_width))
                        .child(treen_base::dismiss_on_outside_press(Some(bounds), move |window, cx| {
                            dismiss.update(cx, |m, cx| m.dismiss(window, cx));
                        }))
                        .child(coming_in(menu.clone(), "dropdown-in", px(-8.), cx));
                    popup::show(bounds, Anchor::TopLeft, cx.theme().space().s4, panel, window, cx);
                })
            })
            .id(self.id)
            .relative()
            .child(trigger)
    }
}
