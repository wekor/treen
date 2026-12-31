//! Lifetime of the subscriptions installed by a Treen window.

use std::{cell::Cell, collections::HashMap};

use gpui::*;

use super::keyboard;

pub(crate) struct Registration {
    owner: EntityId,
    may_be_pressed: Cell<bool>,
    pub(crate) hints: treen_base::TooltipGroup,
    is_current: fn(&Window, EntityId) -> bool,
    _activation: Subscription,
    _release: Subscription,
}

struct Windows {
    entries: HashMap<WindowId, Registration>,
    _keys: Subscription,
    _close: Subscription,
}

impl Global for Windows {}

// During construction GPUI has not installed the first root yet. After replacement
// an external handle can keep the previous root alive, so also check its identity.
pub(crate) fn registration<'a>(window: &Window, cx: &'a App) -> Option<&'a Registration> {
    let id = window.window_handle().window_id();
    let entry = cx.try_global::<Windows>()?.entries.get(&id)?;
    (entry.is_current)(window, entry.owner).then_some(entry)
}

pub(crate) fn registered_root(window: &Window, cx: &App) -> Option<EntityId> {
    Some(registration(window, cx)?.owner)
}

impl Registration {
    pub(crate) fn may_be_pressed(&self) -> bool {
        self.may_be_pressed.get()
    }
}

pub(super) fn track_presses(window: &mut Window) {
    // GPUI arms active styles on mouse-down bubble and clears them in
    // mouse-up capture. Enclose both phases, even for occluding overlays.
    // If propagation stops before mouse-up bubbles, keep the safe eager path.
    window.on_mouse_event(|_: &MouseDownEvent, phase, w, cx| {
        if phase.capture()
            && let Some(r) = registration(w, cx)
        {
            r.may_be_pressed.set(true);
        }
    });
    window.on_mouse_event(|_: &MouseUpEvent, phase, w, cx| {
        if phase.bubble()
            && let Some(r) = registration(w, cx)
        {
            r.may_be_pressed.set(false);
        }
    });
}

impl Windows {
    fn owns(window: &Window, cx: &App) -> bool {
        registered_root(window, cx).is_some()
    }

    fn ensure(cx: &mut App) {
        if cx.has_global::<Self>() {
            return;
        }

        let keys = keyboard::observe_initial_traversal(Self::owns, cx);
        let close = cx.on_window_closed(|cx, id| {
            cx.global_mut::<Self>().entries.remove(&id);
        });
        cx.set_global(Self {
            entries: HashMap::new(),
            _keys: keys,
            _close: close,
        });
    }
}

pub(super) fn attach<V: Render + 'static>(window: &mut Window, cx: &mut Context<V>) {
    Windows::ensure(cx);
    let id = window.window_handle().window_id();
    let owner = cx.entity_id();

    treen_theme::sync_motion(cx);
    let activation = cx.observe_window_activation(window, |_, window, cx| {
        if window.is_window_active() && Windows::owns(window, cx) {
            treen_theme::sync_motion(cx);
        } else if let Some(entry) = registration(window, cx) {
            entry.hints.clear(window);
        }
    });
    // Replacing the entry drops this subscription before the old owner can
    // unregister a newer one.
    let release = cx.on_release(move |_, cx| {
        cx.global_mut::<Windows>().entries.remove(&id);
        crate::overlay::WindowLayers::release_root(id, owner, cx);
    });
    cx.global_mut::<Windows>().entries.insert(
        id,
        Registration {
            owner,
            may_be_pressed: Cell::new(false),
            hints: Default::default(),
            is_current: |window, owner| {
                window
                    .root::<V>()
                    .is_none_or(|root| root.is_some_and(|root| root.entity_id() == owner))
            },
            _activation: activation,
            _release: release,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::{Windows, attach};
    use gpui::{Context, IntoElement, Render, TestAppContext, Window, div};

    struct Page;

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[test]
    fn activation_and_traversal_only_apply_to_the_registered_root() {
        let mut app = TestAppContext::single();
        let register = |window: &mut Window, cx: &mut Context<Page>| {
            attach(window, cx);
            Page
        };
        app.update(|cx| cx.set_reduce_motion(true));
        let (retained, cx) = app.add_window_view(register);
        cx.deactivate_window();
        cx.update(|w, cx| {
            assert!(Windows::owns(w, cx));
            w.replace_root(cx, |_, _| Page);
            assert!(!Windows::owns(w, cx));
            w.activate_window();
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert!(w.is_window_active());
            assert!(cx.reduce_motion());
            w.replace_root(cx, register);
        });
        drop(retained);
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert!(Windows::owns(w, cx));
            assert_eq!(cx.global::<Windows>().entries.len(), 1);
            assert!(cx.reduce_motion());
        });
    }
}
