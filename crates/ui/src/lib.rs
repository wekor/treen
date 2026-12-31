//! Treen provides reusable GPUI components. Pass [`init()`] to GPUI's `open_window`
//! for each window. The host controls the locale and can install a custom theme.
//! Components own their built-in text in `locales/`.
//!
//! ## Common page controls
//!
//! | Purpose | Controls |
//! | --- | --- |
//! | Forms and actions | [`Button`], [`ButtonGroup`], [`Slider`], [`Input`], [`Select`], [`Field`], [`Calendar`], [`DatePicker`], [`Questionnaire`] |
//! | Layout and disclosure | [`Resizable`], [`ResizableGroup`], [`ResizablePanel`], [`Collapsible`], [`Accordion`], [`AccordionItem`] |
//! | Content | [`Typography`], [`Icon`], [`Card`], [`Badge`] |
//! | Charts | [`LayerChart`], [`BarChart`], [`ScatterChart`], [`SegmentedBar`], [`LineChart`], [`AreaChart`], [`PieChart`], [`RadarChart`], [`CandlestickChart`], [`SankeyChart`] |
//! | Data and navigation | [`table`], [`Pagination`], [`TabBar`], [`Sidebar`], [`SidebarItem`], [`VirtualSidebar`] |
//! | Menus and commands | [`DropdownMenu`], [`ContextMenu`], [`menu::PopupMenu`], [`Command`], [`open_command()`] |
//! | Dialogs and feedback | [`open_dialog()`], [`Alert`], [`Notification`], [`Skeleton`] |
//! | Interruptible motion | [`Transition`] |
//!
//! For initials use [`Avatar`]. For a framed icon use [`Icon::with_background`].
//! Use [`Empty`] when a collection has no items and [`Button::copy`] to copy text.
//!
//! ## Example
//!
//! ```no_run
//! use gpui::{IntoElement, ParentElement, SharedString, Styled, div};
//! use treen_theme::ActiveTheme as _;
//! # use treen_ui as treen;
//! use treen::{Button, IconName, Sizable};
//!
//! fn toolbar(label: SharedString, saving: bool, cx: &gpui::App) -> impl IntoElement + use<> {
//!     div().flex().items_center().gap(cx.theme().space().s8).child(
//!         Button::new("save").small().icon(IconName::Check).label(label).disabled(saving),
//!     )
//! }
//! ```

#![warn(missing_docs)]

use std::borrow::Cow;

use gpui::{Refineable as _, StyleRefinement, Styled};
use treen_theme::{ActiveTheme, ColorName};

rust_i18n::i18n!("locales", fallback = "en");

/// Set the process-wide locale and redraw all windows in this GPUI app.
///
/// Components resolve their labels during rendering. The host owns any strings
/// it has already stored, such as an input's placeholder.
pub fn set_locale(locale: &str, cx: &mut gpui::App) {
    if &*rust_i18n::locale() != locale {
        rust_i18n::set_locale(locale);
        cx.refresh_windows();
    }
}

/// Look up built-in component text in the locale selected by the host.
pub(crate) fn tr(key: &'static str) -> &'static str {
    match _rust_i18n_try_translate(&rust_i18n::locale(), key) {
        Some(Cow::Borrowed(text)) => text,
        _ => key,
    }
}

// GPUI primitives used by multiple components.
mod animation;
mod layout;
mod style;
mod text_editor;

// Forms and actions.
mod button;
mod calendar;
mod checkbox;
mod date_picker;
mod field;
mod form;
mod group_box;
mod input;
mod number_input;
mod questionnaire;
mod radio;
mod select;
mod slider;
mod switch;
mod textarea;

// Content.
mod accordion;
mod avatar;
mod badge;
mod card;
mod chart;
mod collapsible;
mod description_list;
mod icon;
mod kbd;
mod link;
mod separator;
mod typography;

// Navigation and data.
mod breadcrumb;
mod pagination;
mod resizable;
mod scrollbar;
mod sidebar;
mod stepper;
pub mod table;
mod tabs;
pub mod tree;
mod virtual_list;

// Menus and dialogs.
mod alert_dialog;
mod command;
mod dialog;
pub mod menu;
mod overlay;
mod popover;
mod sheet;
mod tooltip;

// Feedback.
mod alert;
mod empty;
mod notification;
mod progress;
mod skeleton;
mod spinner;

// Host surfaces.
mod surface;
mod title_bar;

pub use accordion::{Accordion, AccordionItem};
pub use alert::{Alert, error_alert};
pub use alert_dialog::{AlertDialog, open_alert_dialog};
pub use animation::{animated, begin_entrance, rise, rise_in};
pub use avatar::Avatar;
pub use badge::Badge;
pub use breadcrumb::{Breadcrumb, BreadcrumbItem};
pub use button::{Button, ButtonColors, ButtonGroup, ButtonGroupItem, ButtonVariant, ButtonVariants, LinkColor};
pub use calendar::{Calendar, DateSelection};
pub use card::Card;
#[cfg(feature = "decimal")]
pub use chart::Decimal;
pub use chart::{
    AreaChart, BandScale, BarChart, BarDirection, BarGeometry, CandlestickChart, ChartAction, ChartActivation,
    ChartAxis, ChartCurve, ChartData, ChartFill, ChartHitTest, ChartLayer, ChartLayerError, ChartLegendChange,
    ChartLegendItem, ChartLegendPosition, ChartNumber, ChartPath, ChartPoint, ChartScale, ChartSeries, ChartStatus,
    ChartStroke, ChartTime, ChartTooltip, ChartTooltipPosition, ChartTooltipRow, ChartValue, ChartView, ChartViewport,
    LayerChart, LineChart, LinearScale, OrdinalScale, PathCache, PathScope, PieChart, Plot, PlotRenderer, PlotView,
    PointScale, RadarChart, SankeyAlign, SankeyChart, SankeyLabel, SankeyValueScale, Scale, ScaleValue, ScatterChart,
    SegmentScale, SegmentedBar, Shape,
};
pub use checkbox::Checkbox;
pub use collapsible::Collapsible;
pub use command::{Command, CommandGroup, CommandItem, CommandState, open_command};
pub use date_picker::DatePicker;
pub use description_list::{DescriptionItem, DescriptionList};
pub use dialog::{Dialog, DialogDescription, DialogFooter, cancel_dialog, close_dialog, has_dialog, open_dialog};
pub use empty::Empty;
pub use field::{Field, field, picker_trigger};
pub use form::{
    FieldErrors, Form, Saving, fixed_field, form_buttons, form_error, form_field, form_groups, form_input, read_only,
    read_only_state, redraw_on_change, redraw_on_select, v_form, with_error,
};
pub use group_box::GroupBox;
pub use icon::{Icon, IconName, IconNamed};
pub use input::{Input, InputEvent, InputState, inline_search, search_input};
pub use kbd::Kbd;
pub use layout::{abreast, filter_box, h_flex, measure, v_flex};
pub use link::Link;
pub use menu::{
    ContextMenuExt as ContextMenu, DropdownMenu, PopupMenuItem as ContextMenuItem, PopupMenuItem as DropdownMenuItem,
    PopupMenuSub as ContextMenuSub, PopupMenuSub as DropdownMenuSub,
};
pub use notification::{
    Notification, NotificationPosition, notification_list, push_notification, set_notification_position,
};
pub use number_input::NumberInput;
pub use overlay::{Overlay, OverlayId, clear_overlays, modal_layers};
pub use pagination::Pagination;
pub use popover::Popover;
pub use progress::{Progress, ProgressCircle, progress_bar_fraction};
pub use questionnaire::{
    Questionnaire, QuestionnaireAnswer, QuestionnaireChoice, QuestionnaireError, QuestionnaireItem,
    QuestionnaireSchemaError, QuestionnaireShortcuts, QuestionnaireState,
};
pub use radio::{Radio, RadioGroup, radio_mark};
pub use resizable::{Resizable, ResizableGroup, ResizablePanel};
pub use scrollbar::{ScrollableElement, Scrollbar};
pub use select::{MissingSelection, Select, SelectEvent, SelectItem, SelectState, SelectableItem};
pub use separator::Separator;
pub use sheet::{Sheet, SheetSide, cancel_sheet, close_sheet, open_sheet};
pub use sidebar::{Sidebar, SidebarItem, VirtualSidebar, VirtualSidebarScrollHandle};
pub use skeleton::{
    Skeleton, figure_line, or_bar, or_figure, skeleton_bar, skeleton_block, skeleton_control, text_line,
};
pub use slider::Slider;
pub use spinner::Spinner;
pub use stepper::{Stepper, StepperItem};
pub use style::{Sizable, Size, focus_ring, focus_visible, halo, soft_shadow, surface_shadow};
pub use surface::{WindowHandle, init, prewarm_tabular_numbers, transparent_surface};
pub use switch::Switch;
#[allow(deprecated)]
pub use tabs::count_tabs;
pub use tabs::{Tab, TabBar, TabVariant};
pub use textarea::{Textarea, TextareaState};
pub use title_bar::{TITLE_BAR_HEIGHT, title_bar};
pub use tooltip::Tooltip;
pub use treen_assets::LUCIDE_LICENSE;
#[cfg(feature = "embed")]
pub use treen_assets::assets;
pub use treen_base::{LayoutDirection, PopoverState, Pressable, TooltipDefaults, Transition, VirtualList};
pub use typography::{
    SelectableText, Typography, clamped, dash, faint_dash, mono, phrases, selectable_text, text_label, truncated,
};
pub use virtual_list::virtual_list;

/// Apply caller overrides after setting the control defaults.
fn overrides<E: Styled>(style: &StyleRefinement) -> impl FnOnce(E) -> E + '_ {
    move |mut element| {
        element.style().refine(style);
        element
    }
}

#[cfg(test)]
mod tests {
    use gpui::{App, InputEvent as _, KeyUpEvent, Keystroke, Pixels, Point, TestAppContext, VisualTestContext, Window};
    pub(super) use treen_base::test_support::{accessibility_nodes, press};

    pub(super) fn themed_app() -> TestAppContext {
        let app = TestAppContext::single();
        app.update(crate::surface::ensure_app);
        app
    }

    // The caller decides whether to redraw before or after the event.
    pub(super) fn dispatch_key(key: &str, window: &mut Window, cx: &mut App) {
        let keystroke = Keystroke::parse_with_os(key, cx.platform_info().os).unwrap();
        window.dispatch_keystroke(keystroke.clone(), cx);
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    }

    pub(super) fn dispatch_swipe(position: Point<Pixels>, dx: f32, dy: f32, window: &mut Window, cx: &mut App) {
        use gpui::{ScrollDelta, ScrollEvent, TouchPhase, point, px};
        window.dispatch_event(
            ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
                touch_phase: TouchPhase::Started,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
    }

    /// A fast drag can send several mouse positions between two rendered frames.
    pub(super) fn drag_before_draw(cx: &mut VisualTestContext, positions: &[Point<Pixels>]) {
        use gpui::{InputEvent as _, MouseButton, MouseMoveEvent};
        cx.update(|w, cx| {
            for &position in positions {
                let event = MouseMoveEvent {
                    position,
                    pressed_button: Some(MouseButton::Left),
                    ..Default::default()
                };
                w.dispatch_event(event.to_platform_input(), cx);
            }
        });
    }

    /// Hold the pointer across both state transitions, with a real frame in each state.
    pub(super) fn click_across_disable<T: 'static>(
        cx: &mut VisualTestContext,
        view: &gpui::Entity<T>,
        at: gpui::Point<gpui::Pixels>,
        set_disabled: impl Fn(&mut T, bool, &mut gpui::Context<T>),
    ) {
        use gpui::{Modifiers, MouseButton};
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        for disabled in [true, false] {
            cx.update(|w, cx| {
                view.update(cx, |this, cx| {
                    set_disabled(this, disabled, cx);
                    cx.notify();
                });
                w.draw(cx).clear(cx);
            });
        }
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    }
}
