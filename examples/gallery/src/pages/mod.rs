//! Each page defines its own variants. The window owns the example state.

// A self-contained example has one source for the live preview and its copy button.
macro_rules! example {
    ($title:literal, |$cx:ident| $body:expr $(,)?) => {
        $crate::pages::variant(
            $title,
            |_, $cx| treen::gpui::IntoElement::into_any_element($body),
            |_| stringify!($body),
        )
    };
    ($title:literal, $body:expr $(,)?) => {
        $crate::pages::variant(
            $title,
            |_, _| treen::gpui::IntoElement::into_any_element($body),
            |_| stringify!($body),
        )
    };
}

// Pages with a standalone Cargo example expose its entry point alongside the preview.
pub(super) mod accordion;
pub(super) mod alert;
pub(super) mod alert_dialog;
pub(super) mod avatar;
pub(super) mod badge;
pub(super) mod breadcrumb;
pub(super) mod button;
pub(super) mod button_group;
pub(super) mod calendar;
pub(super) mod card;
pub mod chart;
pub(super) mod checkbox;
pub(super) mod collapsible;
pub(super) mod command;
pub(super) mod context_menu;
pub mod date_picker;
pub(super) mod description_list;
pub(super) mod dialog;
pub(super) mod dropdown_menu;
pub(super) mod empty;
pub mod form;
pub(super) mod icon;
pub(super) mod image;
pub(super) mod input;
pub(super) mod kbd;
pub(super) mod link;
pub(super) mod notification;
pub(super) mod number_input;
pub(super) mod pagination;
pub(super) mod popover;
pub(super) mod progress;
pub(super) mod questionnaire;
pub(super) mod radio;
pub mod resizable;
pub(super) mod scrollbar;
pub mod select;
pub(super) mod separator;
pub(super) mod sheet;
pub(super) mod sidebar;
pub(super) mod skeleton;
pub(super) mod slider;
pub(super) mod spinner;
pub(super) mod stepper;
pub mod switch;
pub mod table;
pub(super) mod tabs;
pub(super) mod textarea;
pub mod tooltip;
pub(super) mod tree;
pub(super) mod typography;
pub(super) mod virtual_list;

mod dates;
mod lists;
mod menu;

use std::{cell::OnceCell, rc::Rc};
use treen::theme::ActiveTheme as _;

use treen::gpui::*;

use treen::{IconName, InputState, TextareaState};

use crate::{Gallery, catalog::Component, tr};

struct Preview<'a> {
    examples: &'a Examples,
    window: &'a mut Window,
    id: &'static str,
    index: usize,
    compact: bool,
}

impl Preview<'_> {
    fn trigger(&self, key: &str) -> treen::Button {
        treen::Button::new(self.id).label(tr(key))
    }
}

type RenderPreview = fn(Preview, &mut Context<Gallery>) -> AnyElement;

pub(super) struct Variant {
    pub(super) title: &'static str,
    pub(super) standalone: bool,
    render: RenderPreview,
    pub(super) code: fn(&Examples) -> &'static str,
}

const fn variant(title: &'static str, render: RenderPreview, code: fn(&Examples) -> &'static str) -> Variant {
    Variant {
        title,
        render,
        code,
        standalone: false,
    }
}

const fn standalone(title: &'static str, render: RenderPreview, code: fn(&Examples) -> &'static str) -> Variant {
    Variant {
        title,
        render,
        code,
        standalone: true,
    }
}

fn controls() -> [(&'static str, IconName); 3] {
    [
        ("general", IconName::Settings),
        ("access", IconName::Lock),
        ("files", IconName::Folder),
    ]
}

// Start simulated requests when the preview first appears. Switching to code keeps the draft.
type DemoState<V> = Rc<OnceCell<Entity<V>>>;

#[derive(IntoElement)]
struct Demo<V: Render + 'static> {
    state: DemoState<V>,
    build: fn(&mut Window, &mut Context<V>) -> V,
}

impl<V: Render + 'static> RenderOnce for Demo<V> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.state.get_or_init(|| cx.new(|cx| (self.build)(window, cx))).clone()
    }
}

fn demo<V: Render + 'static>(state: &DemoState<V>, build: fn(&mut Window, &mut Context<V>) -> V) -> AnyElement {
    Demo {
        state: state.clone(),
        build,
    }
    .into_any_element()
}

pub(super) struct Examples {
    pub(super) buttons: button::Buttons,
    pub(super) zoom_percent: i32,
    chart_api_open: bool,
    chart_views: chart::Views,
    chart_example: DemoState<chart::example::Dashboard>,
    chart_live: DemoState<chart::live::Live>,
    // Only initialize editors when their preview is shown, then keep their drafts across navigation.
    pub(crate) icons: OnceCell<icon::Catalog>,
    pub(super) inputs: [OnceCell<Entity<InputState>>; input::VARIANTS.len()],
    pub(super) numbers: [OnceCell<Entity<InputState>>; number_input::VARIANTS.len()],
    pub(super) areas: [OnceCell<Entity<TextareaState>>; textarea::VARIANTS.len()],
    // Usage previews must not share focus, values or scroll positions with the live variants.
    usage_form: OnceCell<Entity<InputState>>,
    usage_input: OnceCell<Entity<InputState>>,
    usage_number: OnceCell<Entity<InputState>>,
    usage_area: OnceCell<Entity<TextareaState>>,
    usage_select: OnceCell<Entity<treen::SelectState>>,
    usage_command: OnceCell<Entity<treen::CommandState>>,
    pub(super) questionnaire_plan: OnceCell<questionnaire::Example>,
    usage_questionnaire: OnceCell<questionnaire::Example>,
    questionnaire_review: OnceCell<questionnaire::Example>,
    pub(super) grouped_command: OnceCell<Entity<treen::CommandState>>,
    pub(super) inline_command: OnceCell<Entity<treen::CommandState>>,
    pub(super) dialog_command: DemoState<treen::CommandState>,
    usage_split: Pixels,
    usage_open: bool,
    usage_section: Option<SharedString>,
    usage_volume: f64,
    usage_scroll: ScrollHandle,
    usage_list: treen::VirtualList,
    usage_tree: tree::Trees,
    fields: [OnceCell<Entity<InputState>>; 2],
    dialog_field: DemoState<InputState>,
    pub(super) scroll: [ScrollHandle; 4],
    pub(super) select: [OnceCell<Entity<treen::SelectState>>; 5],
    pub(super) dates: dates::Dates,
    pub(super) trees: tree::Trees,
    reading_example: DemoState<resizable::example::Reader>,
    sections: [Vec<SharedString>; accordion::VARIANTS.len()],
    sliders: [f64; 4],
    interval: [f64; 2],
    committed: [f64; 2],
    sample_file: bool,
    sample_action: OnceCell<FocusHandle>,
    details_open: bool,
    custom_open: bool,
    rtl_open: bool,
    split: [Pixels; 2],
    pane_weights: [f32; 4],
    hide_preview: bool,
    pub(super) switches: [bool; 5],
    transition_example: DemoState<switch::example::SyncSettings>,
    pub(super) checks: [Option<bool>; checkbox::VARIANTS.len()],
    radio: [ElementId; radio::VARIANTS.len()],
    // The panel examples manage their own selection.
    pub(super) tabs: [usize; 4],
    pub(super) sidebar: [usize; 4],
    pub(super) nested_page: &'static str,
    pub(super) sidebar_guides: bool,
    projects: OnceCell<Rc<[treen::SidebarItem]>>,
    pub(crate) active_project: usize,
    steps: [usize; stepper::VARIANTS.len()],
    step_size: usize,
    toast_position: usize,
    pages: [usize; pagination::VARIANTS.len()],
    pub(super) lists: virtual_list::Lists,
    tables: table::Tables,
    form_example: DemoState<form::example::ProjectForm>,
    table_example: DemoState<table::example::Files>,
    select_example: DemoState<select::example::Teams>,
    date_picker_example: DemoState<date_picker::example::ReportDates>,
}

fn inline(cx: &App) -> Div {
    div().flex().items_center().justify_center().gap(cx.theme().space().s8)
}

fn note(text: SharedString, w: &mut Window, cx: &mut App) {
    treen::push_notification(w, treen::Notification::success(text), cx);
}

impl Examples {
    pub(super) fn new() -> Self {
        Self {
            buttons: Default::default(),
            zoom_percent: 100,
            chart_api_open: false,
            chart_views: Default::default(),
            chart_example: Default::default(),
            chart_live: Default::default(),
            icons: Default::default(),
            usage_form: Default::default(),
            usage_input: Default::default(),
            usage_number: Default::default(),
            usage_area: Default::default(),
            usage_select: Default::default(),
            usage_command: Default::default(),
            questionnaire_plan: Default::default(),
            usage_questionnaire: Default::default(),
            questionnaire_review: Default::default(),
            grouped_command: Default::default(),
            inline_command: Default::default(),
            dialog_command: Default::default(),
            usage_split: px(180.),
            usage_open: true,
            usage_section: Some("sync".into()),
            usage_volume: 35.,
            usage_scroll: ScrollHandle::new(),
            usage_list: treen::VirtualList::uniform(),
            usage_tree: Default::default(),
            fields: Default::default(),
            dialog_field: Default::default(),
            inputs: Default::default(),
            numbers: Default::default(),
            areas: Default::default(),
            scroll: Default::default(),
            select: Default::default(),
            dates: dates::Dates::new(),
            trees: Default::default(),
            reading_example: Default::default(),
            sections: std::array::from_fn(|i| {
                if i == 1 {
                    vec!["sync".into(), "access".into()]
                } else {
                    vec!["sync".into()]
                }
            }),
            sliders: [35., 1.2, 60., 35.],
            interval: [20., 80.],
            committed: [20., 80.],
            sample_file: false,
            sample_action: OnceCell::new(),
            details_open: true,
            custom_open: true,
            rtl_open: true,
            split: [px(180.), px(68.)],
            pane_weights: [1., 1., 2., 1.],
            hide_preview: false,
            switches: [true, false, true, true, true],
            transition_example: Default::default(),
            checks: [Some(false), Some(true), None, Some(false), Some(false)],
            radio: std::array::from_fn(|_| "photo".into()),
            tabs: [0, 1, 1, 0],
            sidebar: [0, 0, 2, 0],
            nested_page: "photo",
            sidebar_guides: false,
            projects: OnceCell::new(),
            active_project: 0,
            steps: [1; stepper::VARIANTS.len()],
            step_size: 2,
            toast_position: 6,
            pages: [2, 5, 2],
            lists: Default::default(),
            tables: Default::default(),
            form_example: Default::default(),
            table_example: Default::default(),
            select_example: Default::default(),
            date_picker_example: Default::default(),
        }
    }

    pub(super) fn render(
        &self,
        component: Component,
        variant: &Variant,
        index: usize,
        compact: bool,
        window: &mut Window,
        cx: &mut Context<Gallery>,
    ) -> AnyElement {
        let preview = Preview {
            examples: self,
            window,
            id: component.title(),
            index,
            compact,
        };
        (variant.render)(preview, cx)
    }
}
