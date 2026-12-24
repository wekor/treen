//! Shared popup placement, focus policies and action scopes.

mod combo_box;
mod modal;
mod popover;
mod popup;
#[cfg(test)]
mod tests;

pub use combo_box::combo_box;
pub use modal::{Modal, focus_within};
pub use popover::{PopoverChange, PopoverState, anchored_popover};
pub(crate) use popup::bind_keys as bind_popup_keys;
pub use popup::{POPUP_PRIORITY, PopupAction, anchored_popup, anchored_submenu, dismiss_on_outside_press};

pub(super) fn bind_keys(cx: &mut gpui::App) {
    modal::bind_keys(cx);
    popover::bind_keys(cx);
    combo_box::bind_keys(cx);
}
