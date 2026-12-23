//! Each window owns its transient UI. Navigation and window close discard all three slots together.

use std::collections::HashMap;

use gpui::{App, Entity, Global, Window, WindowId};

use super::ModalStack;
use crate::{menu::OpenContextMenu, notification::NotificationList};

#[derive(Default)]
pub(crate) struct WindowLayers {
    pub(super) modals: ModalStack,
    pub(crate) menu: Option<OpenContextMenu>,
    pub(crate) toasts: Option<Entity<NotificationList>>,
}

#[derive(Default)]
struct LayerRegistry {
    layers: HashMap<WindowId, WindowLayers>,
    // Closing animations may finish after navigation. Never reuse a pending layer's id.
    next: usize,
}

impl Global for LayerRegistry {}

impl LayerRegistry {
    fn ensure(cx: &mut App) -> &mut Self {
        if !cx.has_global::<Self>() {
            cx.on_window_closed(|cx, id| {
                if cx.has_global::<Self>() {
                    cx.global_mut::<Self>().layers.remove(&id);
                }
            })
            .detach();
            cx.set_global(Self::default());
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

    pub(crate) fn get_mut<'a>(window: &Window, cx: &'a mut App) -> Option<&'a mut Self> {
        if !cx.has_global::<LayerRegistry>() {
            return None;
        }
        cx.global_mut::<LayerRegistry>()
            .layers
            .get_mut(&window.window_handle().window_id())
    }

    pub(crate) fn for_window<'a>(window: &Window, cx: &'a mut App) -> &'a mut Self {
        LayerRegistry::ensure(cx)
            .layers
            .entry(window.window_handle().window_id())
            .or_default()
    }
}

/// Discard the outgoing screen's overlays without firing close handlers or restoring old focus.
pub fn clear_overlays(window: &Window, cx: &mut App) {
    if cx.has_global::<LayerRegistry>() {
        cx.global_mut::<LayerRegistry>()
            .layers
            .remove(&window.window_handle().window_id());
    }
}
