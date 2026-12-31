//! Both date controls start from the same local day.

use treen::DateSelection;
use treen::chrono::{Duration, Local, NaiveDate};

pub(crate) struct Dates {
    pub(crate) today: NaiveDate,
    pub(super) usage_picker: Option<(NaiveDate, NaiveDate)>,
    pub(super) calendars: [DateSelection; 2],
    pub(crate) pickers: [Option<DateSelection>; 4],
}

impl Dates {
    pub(super) fn new() -> Self {
        let today = Local::now().date_naive();
        let day = DateSelection::Day(today);
        let week = DateSelection::Range(today - Duration::days(6), today);
        Self {
            today,
            usage_picker: None,
            calendars: [day, week],
            pickers: [None, Some(week), Some(week), Some(day)],
        }
    }
}
