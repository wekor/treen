//! Unstyled GPUI controls for Treen. The caller owns the current value, layout and appearance.
//!
//! Use [`Pressable`] for actions and [`checkbox`] or [`switch`] for controlled values.
//! Use [`radio_group`] for a single choice among several [`RadioOption`]s.
//! Use [`tab_list`] for manual tab activation and [`bind_keys`] once at startup for
//! [`Modal`], [`menu()`], [`PopoverState`] and [`combo_box`] keyboard handling.
//! Use [`select::SelectState`] for searchable single and multiple selection.
//! Use [`questionnaire::QuestionnaireState`] for a sequence of questions with validation.
//! Use [`command::CommandState`] for a searchable list of commands.
//! Use [`MenuState`] with your own [`MenuPanel`] for nested menu navigation.
//! Use [`VirtualList`] for uniform or measured rows, [`table`] for accessible structure and
//! [`Scrollbar`] to attach pointer input to a scroll handle. [`ToastQueue`] tracks notification lifetimes.
//! Use [`Splitter`] for two panes, [`SliderScale`] for stepped values, [`disclosure`] for a single
//! expandable section and [`accordion`] for a keyboard-navigable group.
//! Use [`chart`] for axis geometry and a keyboard cursor over plotted categories.
//! Use [`Transition`] to animate values that can change direction mid-flight.
//! Give each control a stable ID and an accessible name. Use a tab group to scope custom tab order.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod test_support;

pub mod calendar;
pub mod chart;
mod choice;
pub mod command;
pub mod date_picker;
mod disclosure;
pub mod feedback;
pub mod field;
pub mod input;
mod interaction;
mod menu;
pub mod motion;
mod navigation;
mod overlay;
pub mod questionnaire;
mod resize;
mod scroll;
pub mod select;
mod slider;
pub mod stepper;
pub mod table;
mod toast;
pub mod tree;

pub use choice::{OnToggle, RadioOption, checkbox, radio_group, switch};
pub use disclosure::{AccordionEntry, AccordionOptions, OnAccordionChange, accordion, disclosure};
pub use interaction::{
    ClickHandlers, ControlState, LayoutDirection, Pressable, Step, TooltipDefaults, TooltipGroup, control_root,
    pointer_tooltip,
};
pub use menu::{MenuArrow, MenuEffect, MenuLevel, MenuPanel, MenuRow, MenuState, menu, menu_open_step};
pub use motion::Transition;
pub use navigation::{
    NavigationBranch, NavigationItem, NavigationLayout, NavigationLevel, NavigationRow, NavigationTree, OnTabSelect,
    PageItem, Pagination, TabList, TabListParts, TabSelection, Typeahead, current_destination, navigation_list,
    tab_list, tab_list_with_ids, tab_panel, virtual_navigation, virtual_navigation_view,
};
pub use overlay::{
    Modal, ModalFocus, ModalScope, POPUP_PRIORITY, PopoverChange, PopoverState, PopupAction, anchored_popover,
    anchored_popup, anchored_submenu, combo_box, dismiss_on_outside_press, focus_within,
};
pub use resize::{OnPanelResize, OnResize, PanelGroup, PanelSize, Splitter, resize_handle};
pub use scroll::{ListRevision, ScrollTarget, ScrollThumb, Scrollbar, VirtualList, scroll_bounce};
pub use slider::{OnSlide, SliderInput, SliderScale};
pub use toast::{Toast, ToastFocus, ToastQueue};
pub use tree::{TreeEntry, TreeEvent, TreeItem, TreeModel, TreeState};

/// Install the default shortcuts when using Base on its own. Treen UI does this automatically.
pub fn bind_keys(cx: &mut gpui::App) {
    install_keys(cx, None);
}

/// Install Base and a view layer's defaults below the host's existing shortcuts.
/// Call once per keymap from the view layer. Existing Base shortcuts are preserved.
pub fn bind_keys_with(cx: &mut gpui::App, defaults: fn(&mut gpui::App)) {
    install_keys(cx, Some(defaults));
}

fn install_keys(cx: &mut gpui::App, defaults: Option<fn(&mut gpui::App)>) {
    // Check an internal action in the raw map. A host Unbind hides the effective
    // binding but only clearing the map should make us install defaults again.
    let map = cx.key_bindings();
    let installed = map
        .borrow()
        .bindings()
        .any(|b| b.action().as_any().is::<date_picker::TraverseDates>());
    if installed && defaults.is_none() {
        return;
    }
    // GPUI resolves equal-depth bindings in reverse insertion order.
    let host: Vec<_> = map.borrow().bindings().cloned().collect();
    if !host.is_empty() {
        cx.clear_key_bindings();
    }
    if let Some(bind) = defaults {
        bind(cx);
    }
    if !installed {
        calendar::bind_keys(cx);
        chart::bind_keys(cx);
        date_picker::bind_keys(cx);
        input::bind_keys(cx);
        menu::bind_keys(cx);
        overlay::bind_keys(cx);
        questionnaire::bind_keys(cx);
        table::bind_keys(cx);
        tree::bind_keys(cx);
    }
    if !host.is_empty() {
        cx.bind_keys(host);
    }
}
