//! Controlled calendar. Only navigation and a partial range are local to the mounted grid.
mod model;

pub use model::{DateLimits, DateSelection, Navigation, View};

use crate::Pressable;
use chrono::{Datelike, NaiveDate};
use gpui::*;
use model::Model;
use std::rc::Rc;

/// Called after a complete selection, including when the user confirms the existing value.
pub type OnSelect = Rc<dyn Fn(&DateSelection, &mut Window, &mut App)>;

const CONTEXT: &str = "TreenCalendar";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Action)]
#[action(namespace = treen, no_json)]
enum Command {
    Across(i32),
    Vertical(i32),
    Edge(bool),
    Page { forward: bool, year: bool },
    Select,
}

pub(super) fn bind_keys(cx: &mut App) {
    use Command::*;
    let scope = Some(CONTEXT);
    let page = |key, forward, year| KeyBinding::new(key, Page { forward, year }, scope);
    cx.bind_keys([
        KeyBinding::new("left", Across(-1), scope),
        KeyBinding::new("right", Across(1), scope),
        KeyBinding::new("up", Vertical(-1), scope),
        KeyBinding::new("down", Vertical(1), scope),
        KeyBinding::new("home", Edge(false), scope),
        KeyBinding::new("end", Edge(true), scope),
        page("pageup", false, false),
        page("pagedown", true, false),
        page("shift-pageup", false, true),
        page("shift-pagedown", true, true),
        KeyBinding::new("enter", Select, scope),
        KeyBinding::new("space", Select, scope),
    ]);
}

struct Session {
    model: Model,
    selected: bool,
    focus: FocusHandle,
}

impl Session {
    fn run(&mut self, command: Command, cx: &mut Context<Self>) -> Option<DateSelection> {
        let m = &mut self.model;
        let columns = m.view.columns() as i32;
        cx.notify();
        match command {
            Command::Select => return m.choose(m.cursor),
            Command::Across(delta) => m.move_by(delta),
            Command::Vertical(delta) => m.move_by(columns * delta),
            Command::Edge(end) => {
                let target = if end { columns - 1 } else { 0 };
                m.move_by(target - m.position() as i32 % columns);
            }
            Command::Page { forward, year } => {
                if let Some(date) = m.page(forward, year) {
                    m.cursor = date;
                }
            }
        }
        None
    }
}

/// A grid and its navigation controls for one render. GPUI retains the session by element ID.
pub struct Calendar {
    state: Entity<Session>,
    model: Model,
    selected: bool,
    focus: FocusHandle,
    select: Option<OnSelect>,
    accessibility: bool,
    scan: model::RangeScan,
}

impl Calendar {
    /// Reconcile the owner's value without emitting a user action.
    pub fn mount(
        id: ElementId,
        value: DateSelection,
        limits: impl Into<DateLimits>,
        select: Option<OnSelect>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        Self::mount_with_selection(id, value, true, limits, select, window, cx)
    }

    /// When unselected, the value sets only the initial cursor and day or range mode.
    /// Changing selection status also cancels a draft at the same date.
    pub fn mount_with_selection(
        id: ElementId,
        value: DateSelection,
        selected: bool,
        limits: impl Into<DateLimits>,
        select: Option<OnSelect>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let limits = limits.into();
        let state = window.use_keyed_state((id, "calendar"), cx, |_, cx| Session {
            model: Model::new(value, limits.clone()),
            selected,
            focus: cx.focus_handle().tab_stop(true),
        });
        let model = state.update(cx, |session, _| {
            let model = &mut session.model;
            if session.selected != selected
                || model.value != value
                || model.limits.latest != limits.latest
                || (limits.disabled && !model.limits.disabled)
            {
                session.selected = selected;
                *model = Model::new(value, limits);
            } else {
                // The owner's predicate may have changed while the calendar was open.
                model.limits = limits;
                model.pending = model.pending.filter(|&day| model.limits.allows(day.into()));
            }
            model.clone()
        });
        let focus = state.read(cx).focus.clone();
        Self {
            state,
            model,
            selected,
            focus,
            select,
            accessibility: window.is_a11y_active(),
            scan: model::RangeScan::default(),
        }
    }

    /// The single tab target for the grid, also used when a picker opens.
    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    /// The scope of a cell, either a day, a month or a year.
    pub fn view(&self) -> View {
        self.model.view
    }

    /// The active date for keyboard input. Paging does not commit this value.
    pub fn cursor(&self) -> NaiveDate {
        self.model.cursor
    }

    /// Whether the grid shows a committed selection or a pending first endpoint.
    pub fn has_highlight(&self) -> bool {
        self.selected || self.model.pending.is_some()
    }

    /// Inclusive endpoints when [Self::has_highlight] is true, otherwise the opening dates.
    /// A pending range highlights its first day alone.
    pub fn highlight(&self) -> (NaiveDate, NaiveDate) {
        self.model.pending.map_or_else(|| self.model.value.bounds(), |d| (d, d))
    }

    /// The date of a cell in row-major order, or none outside representable dates.
    pub fn date_at(&self, index: usize) -> Option<NaiveDate> {
        if index >= self.view().columns() * self.view().rows() {
            return None;
        }
        self.model.cell(index)
    }

    /// Whether a day can be selected or a month or year can be opened for browsing.
    pub fn enabled(&self, date: NaiveDate) -> bool {
        self.scan.enabled(&self.model, date)
    }

    /// Whether the corresponding page can be shown.
    pub fn can_navigate(&self, action: Navigation) -> bool {
        if self.model.limits.disabled {
            return false;
        }
        match action {
            Navigation::Previous => self.model.page(false, false).is_some(),
            Navigation::Next => self.model.page(true, false).is_some(),
            Navigation::Toggle(_) => true,
        }
    }

    /// A navigation button which returns focus to the grid on activation.
    pub fn navigation(&self, id: &'static str, action: Navigation) -> Pressable {
        let state = self.state.clone();
        Pressable::new(id)
            .disabled(!self.can_navigate(action))
            .on_click(move |_, window, cx| {
                state.update(cx, |s, cx| {
                    s.focus.focus(window, cx);
                    s.model.navigate(action);
                    cx.notify();
                });
            })
    }

    /// Grid semantics and key input. Header buttons are siblings, outside the key context.
    pub fn grid(&self, label: impl Into<SharedString>) -> Stateful<Div> {
        let grid = div()
            .id("grid")
            .role(Role::Grid)
            .aria_label(label)
            .aria_row_count(self.view().rows())
            .aria_column_count(self.view().columns());
        if self.model.limits.disabled {
            return grid.a11y_synthetic_children(|tree| tree.parent_node().set_disabled());
        }
        let state = self.state.clone();
        let select = self.select.clone();
        grid.track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(move |cmd: &Command, window, cx| {
                let value = state.update(cx, |s, cx| s.run(*cmd, cx));
                if let (Some(value), Some(select)) = (value, &select) {
                    select(&value, window, cx);
                }
            })
    }

    /// An accessible cell. Its ID follows the date, even when two pages overlap.
    /// For changing date limits, use [`Self::cell_with_enabled`] with [`crate::control_root`].
    pub fn cell(&self, date: NaiveDate, column: usize, label: impl Into<SharedString>) -> Stateful<Div> {
        self.cell_with_enabled(date, column, || label.into()).0
    }

    /// Build a cell and return the same enabled flag used by its click handler.
    /// Defer formatting the accessible name until GPUI requests the tree.
    /// Finish with [`crate::control_root`] to cancel presses interrupted by a change in eligibility.
    pub fn cell_with_enabled(
        &self,
        date: NaiveDate,
        column: usize,
        label: impl FnOnce() -> SharedString,
    ) -> (Stateful<Div>, bool) {
        let enabled = self.enabled(date);
        (self.bind_cell(div(), date, column, label, enabled), enabled)
    }

    /// Draw a cell with its current eligibility and bind the grid's click behavior.
    /// The label is evaluated only for assistive technology. The returned div
    /// should contain display content only, since disabled cells can be stateless.
    pub fn render_cell(
        &self,
        date: NaiveDate,
        column: usize,
        label: impl FnOnce() -> SharedString,
        draw: impl FnOnce(bool) -> Div,
    ) -> AnyElement {
        let enabled = self.enabled(date);
        let cell = draw(enabled);
        // A static cell drops any pending press. Assistive technology needs
        // the original date ID even when the cell is no longer interactive.
        if !enabled && !self.accessibility {
            return cell.into_any_element();
        }
        crate::control_root(self.bind_cell(cell, date, column, label, enabled), !enabled)
    }

    fn bind_cell(
        &self,
        cell: Div,
        date: NaiveDate,
        column: usize,
        label: impl FnOnce() -> SharedString,
        enabled: bool,
    ) -> Stateful<Div> {
        let name = match self.view() {
            View::Days => "day",
            View::Months => "month",
            View::Years => "year",
        };
        let mut cell = cell.id((name, date.num_days_from_ce() as usize));
        if self.accessibility {
            let selected = match self.view() {
                View::Days => {
                    let (first, last) = self.highlight();
                    self.has_highlight() && (first..=last).contains(&date)
                }
                View::Months => date.month() == self.cursor().month(),
                View::Years => date.year() == self.cursor().year(),
            };
            cell = cell
                .role(Role::GridCell)
                .aria_column_index(column)
                .aria_label(label())
                .aria_selected(selected);
            if !self.model.limits.disabled && date == self.cursor() {
                cell = cell.aria_active_descendant();
            }
            if !enabled {
                cell = cell.a11y_synthetic_children(|tree| tree.parent_node().set_disabled());
            }
        }
        if !enabled {
            return cell;
        }
        let state = self.state.clone();
        let select = self.select.clone();
        cell.on_click(move |_, window, cx| {
            cx.stop_propagation();
            let value = state.update(cx, |s, cx| {
                s.focus.focus(window, cx);
                let value = s.model.choose(date);
                cx.notify();
                value
            });
            if let (Some(value), Some(select)) = (value, &select) {
                select(&value, window, cx);
            }
        })
    }
}

#[cfg(test)]
mod tests;
