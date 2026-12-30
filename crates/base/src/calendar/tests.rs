use super::{DateLimits, DateSelection, Model, Navigation, View};
use chrono::{Datelike, NaiveDate};
use chrono::{Duration, Weekday};

fn day(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

#[test]
fn presets_keep_the_selection_mode_and_validate_the_whole_range() {
    let first = day(2024, 2, 1);
    let last = day(2024, 2, 3);
    let single = DateSelection::Day(first);
    let range = DateSelection::Range(first, first);
    let limits = DateLimits::default().disabled_date(|date| date == day(2024, 2, 2));
    assert!(limits.allows_preset(single, last.into()));
    assert!(limits.allows_preset(range, range));
    assert!(!limits.allows_preset(single, range));
    assert!(!limits.allows_preset(range, single));
    assert!(!limits.allows_preset(range, (first, last).into()));
}

#[test]
fn disabling_the_whole_grid_preserves_date_rules_when_reenabled() {
    let first = day(2024, 2, 5);
    let second = day(2024, 2, 6);
    let limits = DateLimits::default()
        .disabled_date(move |date| date == second)
        .disabled(true);
    let mut model = Model::new(first.into(), limits.clone());
    for view in [View::Days, View::Months, View::Years] {
        model.view = view;
        assert!(!model.enabled(first));
        assert_eq!(model.choose(first), None);
        assert_eq!(model.view, view);
    }
    assert!(!limits.allows(first.into()));
    let limits = limits.disabled(false);
    assert!(limits.allows(first.into()));
    assert!(!limits.allows(second.into()));
}

#[test]
fn a_grid_scans_each_pending_range_day_once_and_never_caches_across_frames() {
    use super::model::RangeScan;
    use std::{cell::Cell, rc::Rc};
    let calls = Rc::new(Cell::new(0));
    let blocked = Rc::new(Cell::new(None));
    let count = calls.clone();
    let excluded = blocked.clone();
    let start = day(2024, 1, 1);
    let limits = DateLimits::default().disabled_date(move |d| {
        count.set(count.get() + 1);
        excluded.get() == Some(d)
    });
    let mut model = Model::new((start, start).into(), limits);
    model.choose(start);
    for months in [0, 1, 12, 120] {
        model.cursor = start.checked_add_months(chrono::Months::new(months)).unwrap();
        calls.set(0);
        let grid = RangeScan::default();
        for index in 0..42 {
            assert!(grid.enabled(&model, model.cell(index).unwrap()));
        }
        let days = (model.cell(41).unwrap() - start).num_days() + 1;
        assert_eq!(calls.get(), days);
    }
    let leap = day(2024, 2, 29);
    blocked.set(Some(leap));
    let grid = RangeScan::default();
    calls.set(0);
    assert!(!grid.enabled(&model, day(2024, 3, 2)));
    assert!(grid.enabled(&model, day(2024, 2, 28)));
    assert!(!grid.enabled(&model, leap));
    assert_eq!(calls.get(), 60);
    assert!(grid.enabled(&model, day(2023, 12, 30)));
    blocked.set(None);
    assert!(RangeScan::default().enabled(&model, leap));
    model.limits = model.limits.max_span_days(59);
    assert!(!RangeScan::default().enabled(&model, leap));
}

#[test]
fn every_day_has_a_unique_monday_first_slot_including_five_and_six_week_months() {
    for year in [1900, 2000, 2024, 2025, 2026, 2100] {
        for month in 1..=12 {
            let first = day(year, month, 1);
            let start = Model::new(first.into(), DateLimits::default()).cell(0).unwrap();
            assert_eq!(start.weekday(), Weekday::Mon);
            assert!((0..7).contains(&(first - start).num_days()));
            for (index, date) in start.iter_days().take(42).enumerate() {
                if date.month() == month {
                    let model = Model::new(date.into(), DateLimits::default());
                    assert_eq!(model.position(), index);
                    assert_eq!(model.cell(index), Some(date));
                    assert_eq!(model.cell(0), Some(start));
                    assert_eq!(model.cell(41), Some(start + Duration::days(41)));
                }
            }
        }
    }
}

#[test]
fn partial_and_reversed_ranges_never_commit_and_a_single_day_is_valid() {
    let from = day(2024, 1, 29);
    let to = day(2024, 2, 3);
    let value = DateSelection::from((from, to));
    let mut m = Model::new(value, Some(to).into());
    assert_eq!(m.choose(to), None);
    assert_eq!(m.choose(from), None);
    assert_eq!(m.pending, Some(from));
    assert_eq!(m.choose(day(2024, 2, 4)), None);
    assert_eq!(m.pending, Some(from));
    assert_eq!(m.value, value);
    assert_eq!(m.choose(from), Some(DateSelection::Range(from, from)));
    assert!(m.pending.is_none());
    assert_eq!(m.choose(from), None);
    assert_eq!(m.choose(to), Some(value));
}

#[test]
fn month_and_year_navigation_clamp_leap_days_and_preserve_the_first_endpoint() {
    let start = day(2024, 1, 31);
    let mut m = Model::new((start, start).into(), DateLimits::default());
    m.choose(start);
    m.navigate(Navigation::Next);
    assert_eq!(m.cursor, day(2024, 2, 29));
    assert_eq!(m.page(true, true), Some(day(2025, 2, 28)));
    m.navigate(Navigation::Toggle(View::Months));
    assert_eq!(m.choose(m.cell(11).unwrap()), None);
    assert_eq!(m.cursor, day(2024, 12, 29));
    assert_eq!(m.view, View::Days);
    m.navigate(Navigation::Toggle(View::Years));
    let next_year = m.cell(m.position() + 1).unwrap();
    assert_eq!(m.choose(next_year), None);
    assert_eq!(m.pending, Some(start));
    assert_eq!(
        m.choose(next_year),
        Some(DateSelection::Range(start, day(2025, 12, 29)))
    );
}

#[test]
fn latest_is_inclusive_across_day_month_and_year_views() {
    let start = day(2023, 12, 31);
    let latest = day(2024, 2, 9);
    let mut m = Model::new(start.into(), Some(latest).into());
    m.navigate(Navigation::Toggle(View::Years));
    assert!(!m.enabled(day(2025, 1, 1)));
    m.choose(day(2024, 12, 31));
    assert_eq!(m.cursor, latest);
    assert_eq!(m.page(true, false), None);
    m.navigate(Navigation::Toggle(View::Months));
    assert!(!m.enabled(m.cell(2).unwrap()));
    m.choose(m.cell(1).unwrap());
    m.move_by(7);
    assert_eq!(m.choose(m.cursor), Some(DateSelection::Day(latest)));
}

#[test]
fn unrepresentable_adjacent_dates_are_empty_slots() {
    for endpoint in [NaiveDate::MIN, NaiveDate::MAX] {
        let mut m = Model::new(endpoint.into(), DateLimits::default());
        for view in [View::Days, View::Months, View::Years] {
            m.view = view;
            assert_eq!(m.cell(m.position()), Some(endpoint));
            for index in 0..view.columns() * view.rows() {
                let _ = m.cell(index);
            }
            assert_eq!(m.page(endpoint == NaiveDate::MAX, false), None);
        }
    }
}

#[test]
fn inclusive_span_counts_leap_day_and_preserves_the_start_on_rejection() {
    let first = day(2024, 2, 10);
    let last = day(2024, 3, 11);
    let limits = DateLimits::default().max_span_days(31);
    let mut m = Model::new((first, first).into(), limits);
    assert_eq!(m.choose(first), None);
    assert!(m.enabled(last));
    assert!(!m.enabled(day(2024, 3, 12)));
    assert_eq!(m.choose(day(2024, 3, 12)), None);
    assert_eq!(m.pending, Some(first));
    assert_eq!(m.choose(last), Some((first, last).into()));
    m.choose(first);
    let earlier = day(2023, 12, 31);
    m.choose(earlier);
    assert_eq!(m.pending, Some(earlier));
    assert_eq!(m.choose(earlier), Some((earlier, earlier).into()));
}

#[test]
fn disabled_days_block_single_days_ranges_and_presets_even_between_endpoints() {
    let blocked = day(2024, 2, 29);
    let before = day(2024, 2, 28);
    let after = day(2024, 3, 1);
    let limits = DateLimits::default()
        .max_date(after)
        .disabled_date(move |d| d == blocked);
    assert!(!limits.allows(blocked.into()));
    assert!(!limits.allows((before, after).into()));
    assert!(limits.allows(after.into()));
    assert!(!limits.allows(day(2024, 3, 2).into()));
    let mut m = Model::new((before, before).into(), limits);
    m.choose(blocked);
    assert_eq!(m.pending, None);
    m.choose(before);
    assert!(!m.enabled(after));
    assert_eq!(m.choose(after), None);
    assert_eq!(m.pending, Some(before));
    assert_eq!(m.choose(before), Some((before, before).into()));
}
