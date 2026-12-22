use std::collections::{HashMap, HashSet};

use gpui::{App, BorrowAppContext as _, EntityId, Global, Window, WindowId};

/// Each window delivers one callback to invalidate all its animating views.
/// An app update can finish before the platform delivers a frame.
#[derive(Default)]
struct FrameRequests(HashMap<WindowId, HashSet<EntityId>>);

impl Global for FrameRequests {}

/// Request a redraw of a view on the next frame of its window.
///
/// Pass `window.current_view()` while rendering, or the owning view's ID for
/// deferred requests. Repeated requests for a view share a single notification.
/// Call only while the effect is active and motion is enabled.
pub fn request_frame(view: EntityId, window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    if let Some(requests) = cx.try_global::<FrameRequests>() {
        if requests.0.get(&id).is_some_and(|views| views.contains(&view)) {
            return;
        }
    } else {
        cx.on_window_closed(|cx, id| {
            cx.global_mut::<FrameRequests>().0.remove(&id);
        })
        .detach();
    }
    let views = cx.default_global::<FrameRequests>().0.entry(id).or_default();
    views.insert(view);
    if views.len() == 1 {
        window.on_next_frame(move |_, cx| {
            cx.update_global::<FrameRequests, _>(|requests, cx| {
                if let Some(views) = requests.0.get_mut(&id) {
                    for view in views.drain() {
                        cx.notify(view);
                    }
                }
            });
        });
    }
}
