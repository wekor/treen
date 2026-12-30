//! Unstyled GPUI controls for Treen. The caller owns the current value, layout and appearance.
//!
//! Use [`Pressable`] for actions and [`checkbox`] or [`switch`] for controlled values.
//! Use [`radio_group`] for a single choice among several [`RadioOption`]s.
//! Use [`tab_list`] for manual tab activation and [`bind_keys`] once at startup for
//! [`Modal`], [`menu()`], [`PopoverState`] and [`combo_box`] keyboard handling.
//! Use [`select::SelectState`] for searchable single and multiple selection.
//! Use [`command::CommandState`] for a searchable list of commands.
//! Use [`MenuState`] with your own [`MenuPanel`] for nested menu navigation.
//! Use [`VirtualList`] for uniform or measured rows, [`table`] for accessible structure and
//! [`Scrollbar`] to attach pointer input to a scroll handle. [`ToastQueue`] tracks notification lifetimes.
//! Use [`Splitter`] for two panes, [`SliderScale`] for stepped values, [`disclosure`] for a single
//! expandable section and [`accordion`] for a keyboard-navigable group.
//! Use [`Transition`] to animate values that can change direction mid-flight.
//! Give each control a stable ID and an accessible name. Use a tab group to scope custom tab order.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod test_support;

pub mod calendar;
mod choice;
pub mod command;
pub mod date_picker;
mod disclosure;
pub mod field;
pub mod input;
mod interaction;
mod menu;
pub mod motion;
mod navigation;
mod overlay;
mod resize;
mod scroll;
pub mod select;
mod slider;
pub mod table;
mod toast;
pub mod tree;

pub use choice::{OnToggle, RadioOption, checkbox, radio_group, switch};
pub use disclosure::{AccordionEntry, AccordionOptions, OnAccordionChange, accordion, disclosure};
pub use interaction::{ClickHandlers, ControlState, LayoutDirection, Pressable, Step, control_root, pointer_tooltip};
pub use menu::{MenuArrow, MenuEffect, MenuLevel, MenuPanel, MenuRow, MenuState, menu};
pub use motion::Transition;
pub use navigation::{
    NavigationBranch, NavigationItem, NavigationLayout, NavigationLevel, NavigationRow, NavigationTree, PageItem,
    Pagination, Typeahead, navigation_list, tab_list, tab_list_with_ids, virtual_navigation,
};
pub use overlay::{
    Modal, POPUP_PRIORITY, PopoverChange, PopoverState, PopupAction, anchored_popover, anchored_popup,
    anchored_submenu, combo_box, dismiss_on_outside_press, focus_within,
};
pub use resize::{OnPanelResize, OnResize, PanelGroup, PanelSize, Splitter, resize_handle};
pub use scroll::{ScrollTarget, ScrollThumb, Scrollbar, VirtualList, scroll_bounce};
pub use slider::{OnSlide, SliderInput, SliderScale};
pub use toast::{Toast, ToastQueue};
pub use tree::{TreeEntry, TreeEvent, TreeItem, TreeState};

/// Register Treen keyboard shortcuts once when the application starts.
pub fn bind_keys(cx: &mut gpui::App) {
    calendar::bind_keys(cx);
    date_picker::bind_keys(cx);
    input::bind_keys(cx);
    menu::bind_keys(cx);
    overlay::bind_keys(cx);
    table::bind_keys(cx);
    tree::bind_keys(cx);
}
