//! Build a scene from its component module or a shared workload.

use crate::adapters;
use gpui::*;
use harness::{Host, Scene, shared};

mod alert;
mod alert_dialog;
mod avatar;
mod badge;
mod breadcrumb;
mod button;
mod calendar;
mod chart;
mod checkbox;
mod date_picker;
mod description_list;
mod dialog;
mod empty;
mod field;
mod form;
mod group_box;
mod icon;
mod input;
mod kbd;
mod link;
mod list;
mod menu;
mod minimal;
mod notification;
mod number_input;
mod pagination;
mod popover;
mod progress;
mod radio;
mod select;
mod separator;
mod sheet;
mod skeleton;
mod spinner;
mod stepper;
mod switch;
mod table;
mod tabs;
mod textarea;
mod tooltip;
mod tree;
mod typing;

pub fn build(name: &str, window: &mut Window, cx: &mut Context<Host>) -> Box<dyn Scene> {
    match name {
        "image" => shared::images(|src| img(src).size(px(32.))),
        "avatar_image" => shared::images(adapters::avatar),
        "typography" => shared::labels(adapters::label),
        "scrollbar" => shared::scrollbar(adapters::scrollbar),
        "sidebar" => shared::page(adapters::sidebar),
        "form_grid" => shared::page(adapters::form_grid),
        "card" => shared::page(adapters::cards),
        "minimal" => minimal::new(window, cx),
        "form" => form::new(window, cx),
        "typing" => typing::new(window, cx),
        "list" => list::new(window, cx),
        "dialog" => dialog::new(window, cx),
        "button" => button::new(window, cx),
        "button_group" => shared::button_groups(adapters::button_group),
        "checkbox" => checkbox::new(window, cx),
        "radio" => radio::new(window, cx),
        "switch" => switch::new(window, cx),
        "group_box" => group_box::new(window, cx),
        "input" => input::new(window, cx),
        "textarea" => textarea::new(window, cx),
        "number_input" => number_input::new(window, cx),
        "select" => select::new(window, cx),
        "field" => field::new(window, cx),
        "calendar" => calendar::new(window, cx),
        "date_picker" => date_picker::new(window, cx),
        "alert_dialog" => alert_dialog::new(window, cx),
        "sheet" => sheet::new(window, cx),
        "popover" => popover::new(window, cx),
        "menu" => menu::new(window, cx),
        "submenu" => menu::submenu(window, cx),
        "tooltip" => tooltip::new(window, cx),
        "notification" => notification::new(window, cx),
        "table" => table::new(window, cx),
        "tree" => tree::new(window, cx),
        "tabs" => tabs::new(harness::TabWorkload::Plain),
        "tabs_count" => tabs::new(harness::TabWorkload::Count),
        "tabs_update" => tabs::new(harness::TabWorkload::Updating),
        "pagination" => pagination::new(window, cx),
        "breadcrumb" => breadcrumb::new(window, cx),
        "stepper" | "stepper_vertical" | "stepper_click" | "stepper_vertical_click" | "stepper_detail" => {
            stepper::new(name)
        }
        "avatar" => avatar::new(window, cx),
        "badge" => badge::new(window, cx),
        "chart" | "chart_static" => chart::new(name == "chart_static"),
        "icon" => icon::new(window, cx),
        "kbd" => kbd::new(window, cx),
        "link" | "link_active" => link::new(name == "link_active"),
        "separator" => separator::new(window, cx),
        "alert" => alert::new(window, cx),
        "description_list" => description_list::new(window, cx),
        "empty" => empty::new(window, cx),
        "progress" => progress::new(window, cx),
        "skeleton" => skeleton::new(window, cx),
        "spinner" => spinner::new(window, cx),
        _ => unreachable!("harness::args() checked the name"),
    }
}
