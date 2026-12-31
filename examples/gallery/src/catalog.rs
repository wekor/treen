//! Both navigation surfaces use this ordered list. Each entry has a preview and a variant page.
use treen::{IconName, rust_i18n};

use crate::pages::{self, Variant};

macro_rules! catalog {
    ($($id:ident, $title:literal, $icon:ident, $key:ident;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Component { $($id),* }

        impl Component {
            pub const ALL: &[Self] = &[$(Self::$id),*];

            pub fn title(self) -> &'static str {
                match self { $(Self::$id => $title),* }
            }

            pub fn icon(self) -> IconName {
                match self { $(Self::$id => IconName::$icon),* }
            }

            pub fn variants(self) -> &'static [Variant] {
                match self { $(Self::$id => pages::$key::VARIANTS),* }
            }

            pub fn description(self) -> treen::gpui::SharedString {
                match self { $(Self::$id => crate::tr(concat!("descriptions.", stringify!($key)))),* }
            }

            pub fn usage(self) -> &'static Variant {
                match self { $(Self::$id => &pages::$key::USAGE),* }
            }

            fn key(self) -> &'static str {
                match self { $(Self::$id => concat!("names.", stringify!($key))),* }
            }
        }
    };
}

catalog! {
    Accordion, "Accordion", ListCollapse, accordion;
    Alert, "Alert", CircleAlert, alert;
    AlertDialog, "Alert Dialog", MessageSquareWarning, alert_dialog;
    Avatar, "Avatar", CircleUserRound, avatar;
    Badge, "Badge", Badge, badge;
    Breadcrumb, "Breadcrumb", ChevronsRight, breadcrumb;
    Button, "Button", MousePointerClick, button;
    ButtonGroup, "Button Group", Columns3, button_group;
    Calendar, "Calendar", Calendar, calendar;
    Card, "Card", PanelsTopLeft, card;
    Chart, "Chart", ChartColumn, chart;
    Checkbox, "Checkbox", SquareCheck, checkbox;
    Collapsible, "Collapsible", ChevronDown, collapsible;
    Command, "Command", Command, command;
    ContextMenu, "Context Menu", MousePointerClick, context_menu;
    DatePicker, "Date Picker", Calendar, date_picker;
    DescriptionList, "Description List", List, description_list;
    Dialog, "Dialog", AppWindow, dialog;
    DropdownMenu, "Dropdown Menu", Menu, dropdown_menu;
    Empty, "Empty", Inbox, empty;
    Form, "Form", ListChecks, form;
    Icon, "Icon", Shapes, icon;
    Image, "Image", Image, image;
    Input, "Input", TextCursorInput, input;
    Kbd, "Kbd", Keyboard, kbd;
    Link, "Link", Link, link;
    Notification, "Notification", Bell, notification;
    NumberInput, "Number Input", ListOrdered, number_input;
    Pagination, "Pagination", BetweenHorizontalStart, pagination;
    Popover, "Popover", MessageSquare, popover;
    Progress, "Progress", ChartNoAxesColumn, progress;
    Questionnaire, "Questionnaire", ClipboardList, questionnaire;
    Radio, "Radio", CircleDot, radio;
    Resizable, "Resizable", Columns2, resizable;
    Scrollbar, "Scrollbar", List, scrollbar;
    Select, "Select", ListFilter, select;
    Separator, "Separator", Minus, separator;
    Sheet, "Sheet", PanelRight, sheet;
    Sidebar, "Sidebar", PanelLeft, sidebar;
    Skeleton, "Skeleton", Rows3, skeleton;
    Slider, "Slider", SlidersHorizontal, slider;
    Spinner, "Spinner", Loader, spinner;
    Stepper, "Stepper", ListOrdered, stepper;
    Switch, "Switch", ToggleLeft, switch;
    Table, "Table", Table, table;
    Tabs, "Tabs", PanelsTopLeft, tabs;
    Textarea, "Textarea", Type, textarea;
    Tooltip, "Tooltip", MessageCircle, tooltip;
    Tree, "Tree", FolderTree, tree;
    Typography, "Typography", Type, typography;
    VirtualList, "Virtual List", List, virtual_list;
}

impl Component {
    pub fn from_title(title: &str) -> Option<Self> {
        // Keep the original command-line shortcut for the dropdown examples.
        if title.eq_ignore_ascii_case("menu") {
            return Some(Self::DropdownMenu);
        }
        Self::ALL
            .iter()
            .copied()
            .find(|item| item.title().eq_ignore_ascii_case(title))
    }

    pub fn matches(self, query: &str) -> bool {
        let query = query.trim();
        query.is_empty()
            || self.title().to_lowercase().contains(&query.to_lowercase())
            || rust_i18n::t!(self.key(), locale = "zh-CN").contains(query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_unique_and_ordered() {
        assert_eq!(Component::ALL.len(), 51);
        for pair in Component::ALL.windows(2) {
            assert!(pair[0].title().to_lowercase() < pair[1].title().to_lowercase());
        }
    }

    #[test]
    fn each_component_has_its_own_page_and_distinct_variants() {
        let mut keys = std::collections::HashSet::new();
        for &page in Component::ALL {
            let key = page.key();
            assert!(keys.insert(key), "duplicate page for {page:?}");
            assert_eq!(rust_i18n::t!(key, locale = "en"), page.title());
            assert!(
                !page.variants()[0].standalone,
                "{page:?} should start with the component itself"
            );
            let mut titles = std::collections::HashSet::new();
            let description = key.replace("names.", "descriptions.");
            for locale in ["en", "zh-CN"] {
                assert_ne!(rust_i18n::t!(&description, locale = locale), description);
            }
            for variant in page.variants().iter().chain([page.usage()]) {
                let title = variant.title.trim();
                assert!(!title.is_empty(), "empty variant title in {page:?}");
                assert!(titles.insert(title), "duplicate {title} in {page:?}");
                for locale in ["en", "zh-CN"] {
                    assert_ne!(rust_i18n::t!(title, locale = locale), title, "{page:?} in {locale}");
                }
            }
        }
    }

    #[test]
    fn find_components_in_both_languages() {
        assert!(Component::Button.matches("  BuTT  "));
        assert!(Component::ButtonGroup.matches("按钮组"));
        assert!(Component::Questionnaire.matches("问卷"));
        assert!(Component::Image.matches("图片"));
        assert!(Component::ContextMenu.matches("右键"));
        assert!(Component::DropdownMenu.matches("下拉"));
        assert_eq!(Component::from_title("Menu"), Some(Component::DropdownMenu));
        assert_eq!(Component::from_title("dropdown menu"), Some(Component::DropdownMenu));
        assert_eq!(Component::from_title("Context Menu"), Some(Component::ContextMenu));
        assert!(Component::AlertDialog.matches("dialog"));
        assert!(Component::Badge.matches("  BaDGe  "));
        assert!(Component::Badge.matches(&rust_i18n::t!("names.badge", locale = "zh-CN")));
        assert!(Component::Button.matches(&rust_i18n::t!("names.button", locale = "zh-CN")));
        assert!(!Component::Button.matches("spinner"));
    }
}
