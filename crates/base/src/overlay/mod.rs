//! Shared popup placement, focus policies and action scopes.

mod combo_box;
mod menu;
mod modal;
mod popover;
mod popup;
#[cfg(test)]
mod tests;

pub use combo_box::combo_box;
pub use menu::menu;
pub use modal::{Modal, focus_within};
pub use popover::{PopoverChange, PopoverState, anchored_popover};
pub use popup::{POPUP_PRIORITY, PopupAction, anchored_popup, dismiss_on_outside_press};

pub(super) fn bind_keys(cx: &mut gpui::App) {
    modal::bind_keys(cx);
    menu::bind_keys(cx);
    popover::bind_keys(cx);
    combo_box::bind_keys(cx);
}
