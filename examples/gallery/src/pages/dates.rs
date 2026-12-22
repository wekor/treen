//! Both date controls start from the same local day.

use treen::DateSelection;
use treen::chrono::{Duration, Local, NaiveDate};

pub(crate) struct Dates {
    pub(crate) today: NaiveDate,
    pub(super) usage_picker: DateSelection,
    pub(super) calendars: [DateSelection; 2],
    pub(crate) pickers: [DateSelection; 4],
}

impl Dates {
    pub(super) fn new() -> Self {
        let today = Local::now().date_naive();
        let day = DateSelection::Day(today);
        let week = DateSelection::Range(today - Duration::days(6), today);
        Self {
            today,
            usage_picker: day,
            calendars: [day, week],
            pickers: [day, week, week, day],
        }
    }
}
