//! Shared popup placement, focus policies and action scopes.

mod combo_box;
mod modal;
mod popover;
mod popup;
#[cfg(test)]
mod tests;

pub use combo_box::combo_box;
pub use modal::{Modal, ModalFocus, ModalScope, focus_within};
pub use popover::{PopoverChange, PopoverState, anchored_popover};
pub(crate) use popup::bind_keys as bind_popup_keys;
pub use popup::{POPUP_PRIORITY, PopupAction, anchored_popup, anchored_submenu, dismiss_on_outside_press};

use gpui::{FocusHandle, WeakFocusHandle, Window};

/// A trigger can be focused before its first frame. Once mounted, a retained
/// handle alone does not make it a valid return target after removal.
pub(crate) struct FocusReturn {
    handle: WeakFocusHandle,
    require_rendered: bool,
}

impl FocusReturn {
    pub(crate) fn capture(handle: &FocusHandle, window: &Window) -> Self {
        Self {
            handle: handle.downgrade(),
            require_rendered: handle.is_rendered(window),
        }
    }

    pub(crate) fn only_rendered(handle: &FocusHandle) -> Self {
        Self {
            handle: handle.downgrade(),
            require_rendered: true,
        }
    }

    pub(crate) fn target(&self) -> Option<FocusHandle> {
        self.handle.upgrade()
    }

    pub(crate) fn resolve(&self, window: &Window) -> Option<FocusHandle> {
        self.target()
            .filter(|handle| !self.require_rendered || handle.is_rendered(window))
    }
}

pub(super) fn bind_keys(cx: &mut gpui::App) {
    modal::bind_keys(cx);
    popover::bind_keys(cx);
    combo_box::bind_keys(cx);
}
