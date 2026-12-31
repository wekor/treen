//! Common work for each scene. Each app that implements the scene follows
//! its entry here, using the library's ordinary public API and default styling. "Each frame" means
//! the value follows the `frame` argument of `Scene::render`.

pub struct Spec {
    pub name: &'static str,
    pub group: &'static str,
    pub workload: &'static str,
}

const fn spec(name: &'static str, group: &'static str, workload: &'static str) -> Spec {
    Spec { name, group, workload }
}

// --- workload sizes ---

// Composite pages.
pub const FORM_ROWS: usize = 40;
pub const LIST_ROWS: usize = 10_000;
pub const ROW_HEIGHT: f32 = 32.;
/// Overlays open at phase 0 of each period and close at half of it.
pub const OVERLAY_PERIOD: usize = 30;

// Controls.
pub const BUTTONS: usize = 500;
pub const BUTTON_GROUPS: usize = 100;
pub const CHECKBOXES: usize = 500;
pub const RADIO_GROUPS: usize = 50;
pub const RADIO_OPTIONS: usize = 8;
pub const SWITCHES: usize = 300;
pub const GROUP_BOXES: usize = 50;
pub const GROUP_BOX_ITEMS: usize = 4;
pub const INPUTS: usize = 100;
pub const INPUT_CHARS: usize = 2_000;
pub const TEXTAREA_LINES: usize = 5_000;
pub const TEXTAREA_ROWS: usize = 32;
pub const NUMBER_INPUTS: usize = 200;
pub const SELECT_ITEMS: usize = 1_000;
pub const FIELDS: usize = 200;
pub const CALENDARS: usize = 12;
pub const DATE_PICKERS: usize = 50;

// Overlays.
pub const SHEET_WIDTH: f32 = 400.;
pub const SHEET_ROWS: usize = 50;
pub const POPOVERS: usize = 100;
pub const MENU_ITEMS: usize = 200;
pub const MENU_SEPARATOR_EVERY: usize = 10;
pub const SUBMENU_ITEMS: usize = 12;
pub const TOOLTIPS: usize = 200;
/// Frames the pointer rests on one tooltip button before moving to the next: 0.75 s at 120 Hz,
/// 1.5 s at 60 Hz, past both libraries' 500 ms show delay.
pub const TOOLTIP_DWELL: usize = 90;
pub const NOTIFICATION_EVERY: usize = 6;

// Data and navigation.
pub const TABLE_ROWS: usize = 10_000;
pub const TABLE_COLUMNS: usize = 8;
pub const TABLE_COLUMN_WIDTH: f32 = 120.;
pub const TREE_FOLDERS: usize = 100;
pub const TREE_LEAVES: usize = 500;
pub const TABS: usize = 30;

/// Both tab implementations receive the same selection and counts.
#[derive(Clone, Copy)]
pub enum TabWorkload {
    Plain,
    Count,
    Updating,
}

impl TabWorkload {
    pub fn selected(self, frame: usize) -> usize {
        match self {
            Self::Updating => 0,
            _ => frame % TABS,
        }
    }

    pub fn count(self, index: usize, frame: usize) -> Option<usize> {
        match self {
            Self::Plain => None,
            Self::Count => Some(index * 7),
            Self::Updating => Some(index * 7 + frame),
        }
    }
}

pub const PAGINATIONS: usize = 100;
pub const PAGES: usize = 50;
pub const BREADCRUMBS: usize = 200;
pub const BREADCRUMB_ITEMS: usize = 5;
pub const STEPPERS: usize = 100;
pub const STEPS: usize = 5;

// Display.
pub const LABELS: usize = 1_000;
pub const AVATARS: usize = 1_000;
pub const BADGES: usize = 1_000;
pub const ICONS: usize = 3_000;
pub const KBDS: usize = 500;
pub const LINKS: usize = 1_000;
pub const CHARTS: usize = 12;
pub const CHART_POINTS: usize = 48;
pub const SEPARATORS: usize = 500;
pub const ALERTS: usize = 300;
pub const DESCRIPTION_LISTS: usize = 20;
pub const DESCRIPTION_ITEMS: usize = 30;
pub const EMPTIES: usize = 100;
pub const PROGRESS_BARS: usize = 200;
pub const SKELETONS: usize = 1_000;
pub const SPINNERS: usize = 500;

// --- scenes ---

pub const SCENES: &[Spec] = &[
    // Composite pages.
    spec(
        "minimal",
        "composite",
        "one primary button with a check icon, label \"Save\"",
    ),
    spec(
        "form",
        "composite",
        "FORM_ROWS rows in 2 columns: icon, label \"Field {i}\", input \"Value {i}\" 220 px wide, checkbox \"Enabled\" (checked when i is even), small button with check icon \"Apply\"",
    ),
    spec(
        "typing",
        "composite",
        "the form page; input 0 focused at setup; each frame type typing(frame); no redraw",
    ),
    spec(
        "list",
        "composite",
        "virtual list of LIST_ROWS rows, ROW_HEIGHT high: icon, \"Row {i}\" 160 px, \"Secondary text for item {i}\", small button \"Open\"; hover the centre at setup; each frame scroll(); no redraw",
    ),
    spec(
        "dialog",
        "composite",
        "the minimal page; per OVERLAY_PERIOD open a dialog (title \"Edit profile\", a sentence, an input, Cancel and Save buttons), close it at half",
    ),
    // Controls.
    spec(
        "button",
        "controls",
        "BUTTONS buttons \"Button {i}\" wrapping; variant by i % 4: primary, secondary, outline, ghost; loading when (i + frame) % 10 == 0",
    ),
    spec(
        "button_group",
        "controls",
        "BUTTON_GROUPS outlined groups in five columns, each with independent Cut, Copy and Paste buttons",
    ),
    spec(
        "checkbox",
        "controls",
        "CHECKBOXES checkboxes \"Option {i}\" wrapping; checked when (i + frame) % 2 == 0",
    ),
    spec(
        "radio",
        "controls",
        "RADIO_GROUPS groups of RADIO_OPTIONS radios \"Choice {j}\" wrapping; group g selects (g + frame) % RADIO_OPTIONS",
    ),
    spec(
        "switch",
        "controls",
        "SWITCHES switches with a label \"Setting {i}\" wrapping; on when (i + frame) % 2 == 0",
    ),
    spec(
        "group_box",
        "controls",
        "GROUP_BOXES group boxes \"Group {i}\" wrapping, each GROUP_BOX_ITEMS checkboxes \"Item {j}\"; checked when (i + j + frame) % 2 == 0",
    ),
    spec(
        "input",
        "controls",
        "INPUTS inputs \"Value {i}\" in 4 columns; input 0 holds INPUT_CHARS chars, focused at setup with the cursor at the end; each frame type typing(frame); no redraw",
    ),
    spec(
        "textarea",
        "controls",
        "one textarea TEXTAREA_ROWS rows high with TEXTAREA_LINES lines \"Line {n} lorem ipsum dolor sit amet\", focused at setup with the cursor at the end; each frame type typing(frame); no redraw",
    ),
    spec(
        "number_input",
        "controls",
        "NUMBER_INPUTS number inputs (value i, step 1) in 5 columns; input 0 focused at setup; each frame press \"up\"; no redraw",
    ),
    spec(
        "select",
        "controls",
        "one select of SELECT_ITEMS items \"Item {i}\", menu opened at setup; each frame press \"down\"; no redraw",
    ),
    spec(
        "field",
        "controls",
        "FIELDS fields in 2 columns: label \"Field {i}\", description, input; error message shown when (i + frame) % 2 == 0",
    ),
    spec(
        "calendar",
        "controls",
        "CALENDARS single-date calendars in a grid; calendar k shows SIX_WEEKS[k], starting on Monday and selects day (k + frame) % 28 + 1",
    ),
    spec(
        "date_picker",
        "controls",
        "DATE_PICKERS closed date pickers in a grid; picker k shows 2026-01-01 plus (k + frame) days",
    ),
    // Overlays.
    spec(
        "alert_dialog",
        "overlays",
        "the minimal page; per OVERLAY_PERIOD open an alert dialog (title, a sentence, Cancel and Continue), close it at half",
    ),
    spec(
        "sheet",
        "overlays",
        "the minimal page; per OVERLAY_PERIOD open a right sheet SHEET_WIDTH wide (title, SHEET_ROWS rows \"Row {i}\"), close it at half",
    ),
    spec(
        "popover",
        "overlays",
        "POPOVERS buttons \"Open {i}\" wrapping, each a popover trigger; popover 0 opened at setup (a title and 3 lines of text)",
    ),
    spec(
        "menu",
        "overlays",
        "one dropdown menu button; menu of MENU_ITEMS items \"Command {i}\", a separator after every MENU_SEPARATOR_EVERY, opened at setup; each frame press \"down\"; no redraw",
    ),
    spec(
        "submenu",
        "overlays",
        "three menu levels of SUBMENU_ITEMS rows each, second row opens the next level, last row custom; one key per frame to enter both submenus and return",
    ),
    spec(
        "tooltip",
        "overlays",
        "TOOLTIPS buttons with text tooltips in a 20 x 10 grid of 56 x 32 cells from (16, 16); each frame hover the centre of button (frame / TOOLTIP_DWELL) % TOOLTIPS",
    ),
    spec(
        "notification",
        "overlays",
        "the minimal page; every NOTIFICATION_EVERY frames push a notification (title \"Saved {n}\", one line of text), default placement and auto-hide",
    ),
    // Data and navigation.
    spec(
        "table",
        "data",
        "table of TABLE_ROWS x TABLE_COLUMNS text cells \"R{r}C{c}\", TABLE_COLUMN_WIDTH per column, filling the page; hover the centre at setup; each frame scroll(); no redraw",
    ),
    spec(
        "tree",
        "data",
        "tree of TREE_FOLDERS folders \"Folder {f}\" with TREE_LEAVES items \"Item {f}.{i}\" each, all expanded, filling the page; hover the centre at setup; each frame scroll(); no redraw",
    ),
    spec(
        "tabs",
        "data",
        "tab bar of TABS tabs \"Tab {i}\" over a panel \"Content {selected}\"; selected = frame % TABS",
    ),
    spec(
        "tabs_count",
        "data",
        "the tabs scene with the count i * 7 after each label, in the library's small muted text",
    ),
    spec(
        "tabs_update",
        "data",
        "keep tab 0 selected and update every count to i * 7 + frame, including changes in digit count",
    ),
    spec(
        "pagination",
        "data",
        "PAGINATIONS paginations of PAGES pages in a column; pagination k shows page (k + frame) % PAGES + 1",
    ),
    spec(
        "breadcrumb",
        "data",
        "BREADCRUMBS breadcrumbs of BREADCRUMB_ITEMS items \"Level {j}\" in a column",
    ),
    spec(
        "stepper",
        "data",
        "STEPPERS steppers of STEPS steps \"Step {j}\" in a column; stepper k selects (k + frame) % STEPS",
    ),
    spec(
        "stepper_vertical",
        "data",
        "the stepper scene with every stepper laid out vertically",
    ),
    spec(
        "stepper_click",
        "data",
        "the stepper scene with a selection handler on every stepper",
    ),
    spec(
        "stepper_vertical_click",
        "data",
        "the stepper_vertical scene with a selection handler on every stepper",
    ),
    spec(
        "stepper_detail",
        "data",
        "the stepper_vertical scene; every step adds the description \"Details of step {j} in stepper {k}\" and the child text \"Note {j}\"",
    ),
    // Display.
    spec(
        "avatar",
        "display",
        "AVATARS avatars with the initials of \"User {i} Name\", no images, wrapping",
    ),
    spec(
        "badge",
        "display",
        "BADGES text badges \"Tag {i}\" wrapping; color by i % 4: default, primary, success, destructive; outline when (i + frame) % 2 == 0 (Kit: Tag)",
    ),
    spec(
        "icon",
        "display",
        "ICONS icons wrapping, cycling check, close, search, settings, star, bell, calendar, copy, info, user",
    ),
    spec(
        "kbd",
        "display",
        "KBDS key labels wrapping, cycling \"cmd-s\", \"ctrl-shift-p\", \"alt-enter\", \"escape\"",
    ),
    spec("link_active", "display", "LINKS links with URL and activation"),
    spec("link", "display", "LINKS links \"Link {i}\" wrapping"),
    spec(
        "separator",
        "display",
        "SEPARATORS rows of a line of text followed by a horizontal separator",
    ),
    spec(
        "alert",
        "display",
        "ALERTS alerts in a column, kind by i % 4: info, success, warning, error; title and one line of text",
    ),
    spec(
        "description_list",
        "display",
        "DESCRIPTION_LISTS lists of DESCRIPTION_ITEMS pairs \"Label {k}\" / \"Value {k} / {frame % 100}\" in 2 columns",
    ),
    spec(
        "empty",
        "display",
        "EMPTIES empty states (icon, title, description) wrapping",
    ),
    spec(
        "progress",
        "display",
        "PROGRESS_BARS progress bars in a column at (i * 7 + frame) % 101 percent",
    ),
    spec(
        "chart",
        "display",
        "CHARTS charts wrapping, 360 by 200 px, each one series of CHART_POINTS values \"P{k}\" at (k * 7 + i * 13 + frame) % 101; bar, line and area by i % 3; both axes, solid grid, no entrance animation",
    ),
    spec(
        "chart_static",
        "display",
        "the chart scene with values that ignore the frame, as when a parent repaints unchanged charts",
    ),
    spec("skeleton", "display", "SKELETONS skeleton bars wrapping"),
    spec("spinner", "display", "SPINNERS spinners wrapping"),
    spec(
        "image",
        "display",
        "1000 instances of the same 32px image from the Treen Gallery",
    ),
    spec(
        "avatar_image",
        "display",
        "1000 avatars with the same shared 32px image",
    ),
    spec("typography", "display", "LABELS plain labels, Label {i}"),
    spec(
        "scrollbar",
        "data",
        "scroll 24px per frame in a 32000px field with a persistent vertical scrollbar",
    ),
    spec(
        "card",
        "display",
        "100 cards with title, description and body, Treen only",
    ),
    spec(
        "sidebar",
        "data",
        "one expanded sidebar with a header, 20 destinations and a footer",
    ),
    spec(
        "form_grid",
        "controls",
        "100 fields with plain labels and values in two columns",
    ),
];

/// Months with 36 or 37 slots when counting the leading weekdays.
pub const SIX_WEEKS: [&str; CALENDARS] = [
    "2024-09", "2024-12", "2025-03", "2025-06", "2026-03", "2026-08", "2026-11", "2027-05", "2027-08", "2028-01",
    "2028-07", "2028-10",
];

#[cfg(test)]
mod tests {
    use super::{TABS, TabWorkload};

    #[test]
    fn updating_counts_change_digit_length_without_switching_tabs() {
        for frame in [9, 10, 99, 100] {
            assert_eq!(TabWorkload::Updating.selected(frame), 0);
            assert_eq!(TabWorkload::Updating.count(0, frame), Some(frame));
            assert_eq!(TabWorkload::Updating.count(1, frame), Some(7 + frame));
            assert_eq!(TabWorkload::Count.selected(frame), frame % TABS);
            assert_eq!(TabWorkload::Count.count(1, frame), Some(7));
            assert_eq!(TabWorkload::Plain.count(1, frame), None);
        }
    }
}
