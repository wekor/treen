//! Civil dates only. The caller supplies the clock, time zone and business rules.

use chrono::{Datelike, Days, Months, NaiveDate, TimeDelta};
use std::cell::Cell;
use std::rc::Rc;

/// A committed value. A partial range lives only in the calendar session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateSelection {
    /// One date.
    Day(NaiveDate),
    /// Two inclusive endpoints, which can coincide.
    Range(NaiveDate, NaiveDate),
}

impl DateSelection {
    /// Ordered inclusive endpoints. A single day has two equal endpoints.
    pub fn bounds(self) -> (NaiveDate, NaiveDate) {
        match self {
            Self::Day(d) => (d, d),
            Self::Range(a, b) => (a.min(b), a.max(b)),
        }
    }
}

impl From<NaiveDate> for DateSelection {
    fn from(day: NaiveDate) -> Self {
        Self::Day(day)
    }
}

impl From<(NaiveDate, NaiveDate)> for DateSelection {
    fn from((a, b): (NaiveDate, NaiveDate)) -> Self {
        Self::Range(a.min(b), a.max(b))
    }
}

/// The grid currently presented by the calendar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// Monday through Sunday, including the adjacent days that fill each week.
    #[default]
    Days,
    /// All twelve months in the current year.
    Months,
    /// Twelve consecutive years.
    Years,
}

impl View {
    /// Number of columns in the grid.
    pub fn columns(self) -> usize {
        match self {
            Self::Days => 7,
            Self::Months | Self::Years => 3,
        }
    }

    /// Number of data rows. Keep the height stable when paging.
    pub fn rows(self) -> usize {
        match self {
            Self::Days => 6,
            Self::Months | Self::Years => 4,
        }
    }

    fn page_months(self) -> i32 {
        match self {
            Self::Days => 1,
            Self::Months => 12,
            Self::Years => 144,
        }
    }
}

/// Header operations shared with keyboard navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Navigation {
    /// The preceding month, year, or block of years.
    Previous,
    /// The following month, year, or block of years.
    Next,
    /// Toggle between a choice grid and the day grid.
    Toggle(View),
}

/// Constraints shared by the day grid, keyboard activation and picker presets.
#[derive(Clone)]
pub struct DateLimits {
    pub(super) latest: NaiveDate,
    max_days: Option<u32>,
    pub(super) disabled: bool,
    disabled_date: Option<Rc<dyn Fn(NaiveDate) -> bool>>,
}

impl Default for DateLimits {
    fn default() -> Self {
        Self {
            latest: NaiveDate::MAX,
            max_days: None,
            disabled: false,
            disabled_date: None,
        }
    }
}

impl From<Option<NaiveDate>> for DateLimits {
    fn from(latest: Option<NaiveDate>) -> Self {
        Self::default().max_date(latest.unwrap_or(NaiveDate::MAX))
    }
}

impl DateLimits {
    /// Last selectable day, inclusive.
    pub fn max_date(mut self, latest: NaiveDate) -> Self {
        self.latest = latest;
        self
    }

    /// Maximum number of calendar days, including both endpoints. Zero means one day.
    pub fn max_span_days(mut self, days: u32) -> Self {
        self.max_days = Some(days.max(1));
        self
    }

    /// Suspend both browsing and selection without replacing the day predicate.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Exclude days matching this predicate, including days inside a range.
    pub fn disabled_date(mut self, disabled: impl Fn(NaiveDate) -> bool + 'static) -> Self {
        self.disabled_date = Some(Rc::new(disabled));
        self
    }

    /// Test a complete selection without consulting a partially selected range.
    pub fn allows(&self, selection: DateSelection) -> bool {
        let (first, last) = selection.bounds();
        self.within_bounds(first, last) && self.first_disabled(first, last).is_none()
    }

    /// A preset must preserve the picker's selection mode and obey the grid's limits.
    pub fn allows_preset(&self, current: DateSelection, preset: DateSelection) -> bool {
        std::mem::discriminant(&current) == std::mem::discriminant(&preset) && self.allows(preset)
    }

    fn within_bounds(&self, first: NaiveDate, last: NaiveDate) -> bool {
        !self.disabled
            && last <= self.latest
            && self
                .max_days
                .is_none_or(|days| (last - first).num_days() < i64::from(days))
    }

    fn first_disabled(&self, first: NaiveDate, last: NaiveDate) -> Option<NaiveDate> {
        let disabled = self.disabled_date.as_ref()?;
        (0..=(last - first).num_days())
            .map(|i| first + Days::new(i as u64))
            .find(|&day| disabled(day))
    }
}

/// A mounted grid has a fixed start and predicate. Keep this out of the
/// retained session so the next draw and every activation recheck the rules.
#[derive(Default)]
pub(super) struct RangeScan(Cell<Option<Prefix>>);

#[derive(Clone, Copy)]
enum Prefix {
    AllowedThrough(NaiveDate),
    BlockedAt(NaiveDate),
}

impl RangeScan {
    pub(super) fn enabled(&self, model: &Model, date: NaiveDate) -> bool {
        let Some(start) = model.pending.filter(|&d| model.view == View::Days && d <= date) else {
            return model.enabled(date);
        };
        if !model.limits.within_bounds(start, date) {
            return false;
        }
        let first = match self.0.get() {
            Some(Prefix::BlockedAt(day)) => return date < day,
            Some(Prefix::AllowedThrough(day)) if day >= date => return true,
            Some(Prefix::AllowedThrough(day)) => day + Days::new(1),
            None => start,
        };
        let blocked = model.limits.first_disabled(first, date);
        self.0
            .set(Some(blocked.map_or(Prefix::AllowedThrough(date), Prefix::BlockedAt)));
        blocked.is_none()
    }
}

#[derive(Clone)]
pub(super) struct Model {
    pub value: DateSelection,
    pub limits: DateLimits,
    pub cursor: NaiveDate,
    pub pending: Option<NaiveDate>,
    pub view: View,
}

fn shift_months(date: NaiveDate, months: i32) -> Option<NaiveDate> {
    if months < 0 {
        date.checked_sub_months(Months::new(months.unsigned_abs()))
    } else {
        date.checked_add_months(Months::new(months as u32))
    }
}

impl Model {
    pub(super) fn new(value: DateSelection, limits: DateLimits) -> Self {
        Self {
            value,
            cursor: value.bounds().0.min(limits.latest),
            limits,
            pending: None,
            view: View::Days,
        }
    }

    pub(super) fn position(&self) -> usize {
        match self.view {
            View::Days => {
                let offset = self.cursor.day0();
                let first = self.cursor - Days::new(offset.into());
                (first.weekday().num_days_from_monday() + offset) as usize
            }
            View::Months => self.cursor.month0() as usize,
            View::Years => self.cursor.year().rem_euclid(12) as usize,
        }
    }

    fn shifted(&self, cells: i32) -> Option<NaiveDate> {
        match self.view {
            View::Days => self.cursor.checked_add_signed(TimeDelta::days(cells.into())),
            View::Months => shift_months(self.cursor, cells),
            View::Years => shift_months(self.cursor, 12 * cells),
        }
    }

    /// The cursor's day is preserved if possible, otherwise clamped to the end of the month.
    pub(super) fn cell(&self, index: usize) -> Option<NaiveDate> {
        self.shifted(index as i32 - self.position() as i32)
    }

    pub(super) fn enabled(&self, date: NaiveDate) -> bool {
        if self.limits.disabled {
            return false;
        }
        match self.view {
            View::Days => {
                // An earlier date replaces the first endpoint instead of completing a reversed range.
                let start = self.pending.filter(|&start| start <= date).unwrap_or(date);
                self.limits.allows(DateSelection::Range(start, date))
            }
            View::Months => (date.year(), date.month()) <= (self.limits.latest.year(), self.limits.latest.month()),
            View::Years => date.year() <= self.limits.latest.year(),
        }
    }

    pub(super) fn move_by(&mut self, cells: i32) {
        if let Some(date) = self.shifted(cells) {
            self.cursor = date.min(self.limits.latest);
        }
    }

    pub(super) fn page(&self, forward: bool, by_year: bool) -> Option<NaiveDate> {
        let months = if by_year && self.view == View::Days {
            12
        } else {
            self.view.page_months()
        };
        let next = shift_months(self.cursor, if forward { months } else { -months })?;
        let in_bounds = next.min(self.limits.latest);
        let different = match self.view {
            View::Days => (in_bounds.year(), in_bounds.month()) != (self.cursor.year(), self.cursor.month()),
            View::Months => in_bounds.year() != self.cursor.year(),
            View::Years => in_bounds.year().div_euclid(12) != self.cursor.year().div_euclid(12),
        };
        different.then_some(in_bounds)
    }

    pub(super) fn navigate(&mut self, action: Navigation) {
        match action {
            Navigation::Previous | Navigation::Next => {
                if let Some(day) = self.page(action == Navigation::Next, false) {
                    self.cursor = day;
                }
            }
            Navigation::Toggle(view) => {
                self.view = if self.view == view { View::Days } else { view };
            }
        }
    }

    /// Choosing a month or year only moves the cursor. A second, earlier endpoint starts a fresh range.
    pub(super) fn choose(&mut self, date: NaiveDate) -> Option<DateSelection> {
        if !self.enabled(date) {
            return None;
        }
        self.cursor = date.min(self.limits.latest);
        if self.view != View::Days {
            self.view = View::Days;
            return None;
        }
        match self.value {
            DateSelection::Day(_) => Some(DateSelection::Day(date)),
            DateSelection::Range(..) => match self.pending.take() {
                Some(start) if start <= date => Some(DateSelection::Range(start, date)),
                _ => {
                    self.pending = Some(date);
                    None
                }
            },
        }
    }
}
