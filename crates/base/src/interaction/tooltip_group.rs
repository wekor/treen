//! A window shares one pending or visible hint. Trigger identity follows
//! the existing focus handle, including when a cached subtree replays its hitbox.

use super::tooltip::{HintContent, TooltipBuilder};
use gpui::*;
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    sync::LazyLock,
    time::Duration,
};

/// Application preferences for shared hints. Set them with `cx.set_global(defaults)`.
/// Individual controls may override the initial delay. Keyboard focus is always immediate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooltipDefaults {
    /// Time over the first trigger before a hint opens.
    pub show_delay: Duration,
    /// How long a nearby trigger may take over without another wait.
    pub grace_period: Duration,
    /// Animate the position and width when changing triggers.
    pub move_transition: bool,
}

impl Global for TooltipDefaults {}

impl Default for TooltipDefaults {
    fn default() -> Self {
        Self {
            show_delay: Duration::from_millis(500),
            grace_period: Duration::from_millis(300),
            move_transition: true,
        }
    }
}

impl TooltipDefaults {
    /// Read the host's preferences without allocating state for the default case.
    pub fn global(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }
}

/// Shared pointer timing for hints in a single window.
#[derive(Clone, Default)]
pub struct TooltipGroup(Rc<State>);

#[derive(Default)]
struct State {
    active: RefCell<Option<Active>>,
    claimed: Cell<bool>,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Waiting,
    Visible,
    Grace,
    Pressed,
    Dismissed,
}

struct Active {
    trigger: Weak<Trigger>,
    hit: HitboxId,
    bounds: Bounds<Pixels>,
    phase: Phase,
    timer: Option<Task<()>>,
    keys: Subscription,
}

// Use a private, window-local slot at the root path. A replaced root must
// not inherit its predecessor's group, even if the host keeps it alive.
static ROOT: LazyLock<GlobalElementId> = LazyLock::new(GlobalElementId::default);

struct Mounted {
    owner: EntityId,
    group: Weak<State>,
}

pub(super) enum Content {
    Text(SharedString),
    Custom(TooltipBuilder),
}

pub(super) struct Trigger {
    pub group: TooltipGroup,
    pub focus: WeakFocusHandle,
    pub content: Content,
    pub delay: Option<Duration>,
    pub placement: Anchor,
}

impl Trigger {
    // Only the two GPUI listeners own the trigger after paint. Replaying a
    // cached view keeps them alive. Removing a trigger retires its hint.
    pub fn track(self: &Rc<Self>, hit: &Hitbox, window: &Window) {
        let mut current = self.group.0.active.borrow_mut();
        if let Some(active) = current.as_mut()
            && active
                .trigger
                .upgrade()
                .is_some_and(|previous| previous.focus == self.focus)
        {
            if active.bounds != hit.bounds && !hit.bounds.contains(&window.mouse_position()) {
                *current = None;
                return;
            }
            active.hit = hit.id;
            active.bounds = hit.bounds;
            active.trigger = Rc::downgrade(self);
        }
    }

    pub fn listen(self: Rc<Self>, hit: &Hitbox, window: &mut Window) {
        let (hit, bounds) = (hit.id, hit.bounds);
        let pointer = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            // GPUI captures from the root down, then bubbles from the innermost
            // hit out. Claim only the hint so parent mouse listeners still run.
            let claimed = &pointer.group.0.claimed;
            if phase.capture() {
                claimed.set(false);
            } else if event.pressed_button.is_none()
                && hit.is_hovered(window)
                && !cx.has_active_drag()
                && !claimed.replace(true)
            {
                pointer.enter(hit, bounds, false, window, cx);
            }
        });
        window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
            if !phase.bubble() {
                return;
            }
            match event.phase {
                TouchPhase::Started if !window.default_prevented() && hit.is_hovered(window) => {
                    self.enter(hit, bounds, true, window, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                }
                TouchPhase::Ended | TouchPhase::Cancelled
                    if self
                        .group
                        .0
                        .active
                        .borrow()
                        .as_ref()
                        .is_some_and(|a| a.phase == Phase::Pressed && a.hit == hit) =>
                {
                    self.group.clear(window);
                    cx.stop_propagation();
                }
                _ => {}
            }
        });
    }

    fn enter(self: &Rc<Self>, hit: HitboxId, bounds: Bounds<Pixels>, press: bool, window: &mut Window, cx: &mut App) {
        let mut current = self.group.0.active.borrow_mut();
        if !press
            && current
                .as_ref()
                .is_some_and(|a| a.hit == hit && a.phase != Phase::Grace)
        {
            return;
        }
        let warm = current
            .as_ref()
            .is_some_and(|a| a.trigger.strong_count() > 0 && matches!(a.phase, Phase::Visible | Phase::Grace));
        let delay = self.delay.unwrap_or_else(|| TooltipDefaults::global(cx).show_delay);
        let (phase, timer) = if press {
            (Phase::Pressed, None)
        } else if warm || delay.is_zero() {
            (Phase::Visible, None)
        } else {
            (Phase::Waiting, Some(self.group.timer(delay, window, cx)))
        };
        // Direct switches keep the same window-level Escape subscription.
        let keys = current
            .take()
            .map_or_else(|| self.group.observe_keys(window, cx), |a| a.keys);
        *current = Some(Active {
            trigger: Rc::downgrade(self),
            hit,
            bounds,
            phase,
            timer,
            keys,
        });
        window.refresh();
    }
}

impl TooltipGroup {
    pub(super) fn mounted(id: &GlobalElementId, window: &mut Window) -> Option<Self> {
        window.with_element_state(&ROOT, |slot: Option<Option<Mounted>>, _| {
            let mount = slot.flatten();
            let group = mount
                .as_ref()
                .filter(|m| id.first() == Some(&ElementId::View(m.owner)))
                .and_then(|m| m.group.upgrade())
                .map(Self);
            (group, mount)
        })
    }

    fn observe_keys(&self, window: &Window, cx: &mut App) -> Subscription {
        let owner = window.window_handle();
        let weak = Rc::downgrade(&self.0);
        cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != owner {
                return;
            }
            let Some(state) = weak.upgrade() else { return };
            let mut current = state.active.borrow_mut();
            let Some(active) = current.as_mut() else { return };
            let key = &event.keystroke;
            if active.trigger.strong_count() > 0
                && key.key == "escape"
                && !key.modifiers.modified()
                && matches!(active.phase, Phase::Visible | Phase::Grace)
            {
                cx.stop_propagation();
                active.phase = Phase::Dismissed;
                active.timer = None;
            } else {
                *current = None;
            }
            window.refresh();
        })
    }

    fn timer(&self, delay: Duration, window: &mut Window, cx: &mut App) -> Task<()> {
        let weak = Rc::downgrade(&self.0);
        window.spawn(cx, async move |cx| {
            cx.background_executor().timer(delay).await;
            let Some(state) = weak.upgrade() else { return };
            let _ = cx.update(|window, _| {
                let mut current = state.active.borrow_mut();
                let Some(active) = current.as_mut() else { return };
                if active.phase == Phase::Waiting && active.hit.is_hovered(window) {
                    active.phase = Phase::Visible;
                } else {
                    *current = None;
                }
                window.refresh();
            });
        })
    }

    fn leave(&self, window: &mut Window, cx: &mut App) {
        let mut current = self.0.active.borrow_mut();
        let Some(active) = current.as_mut() else { return };
        if matches!(active.phase, Phase::Pressed | Phase::Grace) || active.hit.is_hovered(window) {
            return;
        }
        let grace = TooltipDefaults::global(cx).grace_period;
        if active.phase == Phase::Visible && active.trigger.strong_count() > 0 && !grace.is_zero() {
            active.phase = Phase::Grace;
            active.timer = Some(self.timer(grace, window, cx));
        } else {
            *current = None;
        }
        window.refresh();
    }

    /// Cancel any pending or visible hint when the window loses activation.
    pub fn clear(&self, window: &mut Window) {
        if self.0.active.borrow_mut().take().is_some() {
            window.refresh();
        }
    }

    /// Mount before the window's content. GPUI still arbitrates the tooltip
    /// layer with standalone hints, drags and system prompts.
    pub fn layer(
        &self,
        window: &mut Window,
        cx: &mut App,
        draw: fn(SharedString, Bounds<Pixels>, Anchor, bool, &mut Window, &mut App) -> AnyElement,
    ) -> Option<impl IntoElement + use<>> {
        let mount = Mounted {
            owner: window.current_view(),
            group: Rc::downgrade(&self.0),
        };
        window.with_element_state(&ROOT, |_, _| ((), Some(mount)));
        let phase = {
            let mut current = self.0.active.borrow_mut();
            let active = current.as_ref()?;
            if active.trigger.strong_count() == 0 {
                *current = None;
                return None;
            }
            active.phase
        };
        let view = matches!(phase, Phase::Visible | Phase::Grace | Phase::Pressed).then(|| {
            window.use_keyed_state("treen-pointer-hint", cx, |_, _| Panel {
                group: self.clone(),
                draw,
                custom: None,
            })
        });
        let group = self.clone();
        Some(
            canvas(
                move |_, w, _| {
                    if let Some(view) = view
                        && !w.last_input_was_keyboard()
                    {
                        w.set_tooltip(AnyTooltip {
                            view: view.into(),
                            mouse_position: w.mouse_position(),
                            check_visible_and_update: Rc::new(|_, _, _| true),
                        });
                    }
                },
                move |_, _, w, _| {
                    let leave = group.clone();
                    w.on_mouse_event(move |_: &MouseMoveEvent, phase, w, cx| {
                        if phase.capture() {
                            leave.leave(w, cx);
                        }
                    });
                    let press = group.clone();
                    w.on_mouse_event(move |_: &MouseDownEvent, phase, w, _| {
                        if phase.capture()
                            && let Some(active) = press.0.active.borrow_mut().as_mut()
                        {
                            active.timer = None;
                            active.phase = Phase::Dismissed;
                            w.refresh();
                        }
                    });
                    let scroll = group.clone();
                    w.on_mouse_event(move |_: &ScrollEvent, phase, w, _| {
                        if phase.capture() {
                            scroll.clear(w);
                        }
                    });
                    w.on_mouse_event(move |_: &MouseExitEvent, phase, w, _| {
                        if phase.capture() {
                            group.clear(w);
                        }
                    });
                },
            )
            .absolute(),
        )
    }
}

struct Panel {
    group: TooltipGroup,
    custom: Option<(WeakFocusHandle, ElementId, AnyView)>,
    draw: fn(SharedString, Bounds<Pixels>, Anchor, bool, &mut Window, &mut App) -> AnyElement,
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.group.0.active.borrow();
        let Some(active) = current.as_ref() else {
            return Empty.into_any_element();
        };
        let Some(trigger) = active.trigger.upgrade() else {
            return Empty.into_any_element();
        };
        let grace = active.phase == Phase::Grace;
        let (bounds, hit) = (active.bounds, active.hit);
        drop(current);
        let content = match &trigger.content {
            Content::Text(text) => {
                self.custom = None;
                (self.draw)(text.clone(), bounds, trigger.placement, grace, window, cx)
            }
            Content::Custom(hint) => {
                // Build only when the delay has elapsed. The view continues to
                // render live data while the pointer stays on this trigger.
                let view = match &self.custom {
                    Some((owner, key, view)) if *owner == trigger.focus && *key == hint.key => view.clone(),
                    _ => {
                        let view = (hint.build)(window, cx);
                        self.custom = Some((trigger.focus.clone(), hint.key.clone(), view.clone()));
                        view
                    }
                };
                anchored()
                    .anchor(trigger.placement.opposite())
                    .attach(bounds, trigger.placement)
                    .child(view)
                    .into_any_element()
            }
        };
        if grace {
            return content;
        }
        HintContent {
            hit: Some(hit),
            child: content,
            batch: matches!(trigger.content, Content::Text(_)),
        }
        .into_any()
    }
}
