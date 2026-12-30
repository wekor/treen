//! Notifications follow the window. Dialogs, sheets and menus follow its Treen root.

use std::collections::HashMap;

use gpui::{App, Entity, EntityId, Global, Subscription, Window, WindowId};
use smallvec::SmallVec;

use super::ModalStack;
use crate::{NotificationPosition, menu::OpenContextMenu, notification::NotificationList, surface::registered_root};

#[derive(Default)]
pub(crate) struct WindowLayers {
    root: Option<RootLayers>,
    pub(crate) notification_position: Option<NotificationPosition>,
    pub(crate) toasts: SmallVec<[Entity<NotificationList>; 1]>,
}

#[derive(Default)]
pub(crate) struct RootLayers {
    // Hosts that mount the layers manually use clear_overlays when they navigate.
    owner: Option<EntityId>,
    pub(super) modals: ModalStack,
    pub(crate) menu: Option<OpenContextMenu>,
}

struct LayerRegistry {
    layers: HashMap<WindowId, WindowLayers>,
    // Closing animations may finish after navigation. Never reuse a pending layer's id.
    next: usize,
    _close: Subscription,
    _quit: Subscription,
}

impl Global for LayerRegistry {}

impl LayerRegistry {
    fn ensure(cx: &mut App) -> &mut Self {
        if !cx.has_global::<Self>() {
            let close = cx.on_window_closed(|cx, id| {
                cx.global_mut::<Self>().layers.remove(&id);
            });
            // GPUI can shut down all windows without sending individual close events.
            let quit = cx.on_app_quit(|cx| {
                cx.global_mut::<Self>().layers.clear();
                std::future::ready(())
            });
            cx.set_global(Self {
                layers: HashMap::new(),
                next: 0,
                _close: close,
                _quit: quit,
            });
        }
        cx.global_mut::<Self>()
    }
}

impl WindowLayers {
    /// Assign an app-wide ID so late callbacks cannot target a replacement in another window.
    pub(super) fn next_modal(cx: &mut App) -> usize {
        let registry = LayerRegistry::ensure(cx);
        registry.next += 1;
        registry.next
    }

    pub(crate) fn get<'a>(window: &Window, cx: &'a App) -> Option<&'a Self> {
        cx.try_global::<LayerRegistry>()?
            .layers
            .get(&window.window_handle().window_id())
    }

    fn get_mut(id: WindowId, cx: &mut App) -> Option<&mut Self> {
        if !cx.has_global::<LayerRegistry>() {
            return None;
        }
        cx.global_mut::<LayerRegistry>().layers.get_mut(&id)
    }

    pub(crate) fn for_window<'a>(window: &Window, cx: &'a mut App) -> &'a mut Self {
        LayerRegistry::ensure(cx)
            .layers
            .entry(window.window_handle().window_id())
            .or_default()
    }

    pub(crate) fn release_root(id: WindowId, owner: EntityId, cx: &mut App) {
        if let Some(layers) = Self::get_mut(id, cx)
            && layers.root.as_ref().is_some_and(|root| root.owner == Some(owner))
        {
            layers.root = None;
        }
    }
}

impl RootLayers {
    pub(crate) fn get<'a>(window: &Window, cx: &'a App) -> Option<&'a Self> {
        let root = WindowLayers::get(window, cx)?.root.as_ref()?;
        (root.owner == registered_root(window, cx)).then_some(root)
    }

    pub(crate) fn get_mut<'a>(window: &Window, cx: &'a mut App) -> Option<&'a mut Self> {
        let owner = registered_root(window, cx);
        let layers = WindowLayers::get_mut(window.window_handle().window_id(), cx)?;
        if layers.root.as_ref()?.owner != owner {
            layers.root = None;
        }
        layers.root.as_mut()
    }

    pub(crate) fn for_window<'a>(window: &Window, cx: &'a mut App) -> &'a mut Self {
        let owner = registered_root(window, cx);
        let layers = WindowLayers::for_window(window, cx);
        if layers.root.as_ref().is_some_and(|root| root.owner != owner) {
            layers.root = None;
        }
        layers.root.get_or_insert_with(|| Self {
            owner,
            ..Self::default()
        })
    }
}

/// Discard the outgoing screen's overlays without firing close handlers or restoring old focus.
pub fn clear_overlays(window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    if let Some(layers) = WindowLayers::get_mut(id, cx) {
        layers.root = None;
        layers.toasts = SmallVec::new();
        window.defer(cx, |window, _| window.refresh());
    }
}
