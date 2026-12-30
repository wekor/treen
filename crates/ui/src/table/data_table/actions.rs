//! Expand controls, sorting and row actions.

use std::rc::Rc;
use treen_theme::StatusColor;

use crate::icon::DirectionIcons as _;
use crate::menu::{DropdownMenu as _, PopupMenuItem};
use crate::{ActiveTheme as _, Button, ButtonVariants as _, Icon, IconName, LayoutDirection, Sizable as _};
use gpui::*;

use super::Column;

/// Show a trailing chevron only for rows that can be opened.
pub fn chevron_column<T: 'static, K>(opens: fn(&T) -> bool) -> Column<T, K> {
    Column::new("", px(40.), move |row: &T, cx| {
        if !opens(row) {
            return div().into_any_element();
        }
        div()
            .text_color(cx.theme().strong_border())
            .child(Icon::new(LayoutDirection::global(cx).forward()).small())
            .into_any_element()
    })
    .right()
    .no_total()
}

/// Point down for an expanded row and forward for a collapsed row.
pub fn expand_icon(open: bool, cx: &App) -> AnyElement {
    let icon = LayoutDirection::global(cx).disclosure(open);
    div()
        .text_color(cx.theme().muted_foreground)
        .child(Icon::new(icon).small())
        .into_any_element()
}

/// Show the sort direction. `Some(true)` means descending and `None` means unsorted.
pub fn sort_button(id: impl Into<ElementId>, on: Option<bool>) -> Button {
    Button::new(id).ghost().xsmall().icon(sort_icon(on))
}

pub(super) fn sort_icon(on: Option<bool>) -> IconName {
    match on {
        Some(true) => IconName::SortDescending,
        Some(false) => IconName::SortAscending,
        None => IconName::ChevronsUpDown,
    }
}

type RowActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Visual emphasis for reversible and destructive row actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ActionTone {
    #[default]
    Plain,
    Warning,
    Destructive,
}

/// One entry of a row's actions menu.
pub struct RowAction {
    label: SharedString,
    icon: Icon,
    tone: ActionTone,
    disabled: bool,
    run: RowActionHandler,
}

impl RowAction {
    /// Create a labeled menu action with an icon and activation handler.
    pub fn new(
        label: impl Into<SharedString>,
        icon: impl Into<Icon>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            icon: icon.into(),
            tone: ActionTone::Plain,
            disabled: false,
            run: Rc::new(run),
        }
    }

    /// Place this destructive action in the final group.
    pub fn destructive(mut self) -> Self {
        self.tone = ActionTone::Destructive;
        self
    }

    /// Apply the warning color to this action.
    pub fn warning(mut self) -> Self {
        self.tone = ActionTone::Warning;
        self
    }

    /// Keep the menu item visible but prevent activation.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Return an empty title so the actions column keeps its width.
pub fn actions_title() -> &'static str {
    ""
}

/// Suggested width of a column containing the actions menu.
pub const ACTIONS_WIDTH: Pixels = px(72.);

/// Open a row menu with destructive actions grouped at the end.
pub fn actions(id: impl Into<ElementId>, actions: Vec<RowAction>) -> AnyElement {
    let actions: Rc<Vec<RowAction>> = Rc::new(actions);
    Button::new(id)
        .ghost()
        .small()
        .icon(IconName::Ellipsis)
        .accessibility_label(crate::tr("common.row_actions"))
        .dropdown_menu(move |mut menu, _, cx| {
            let (plain, destructive): (Vec<&RowAction>, Vec<&RowAction>) =
                actions.iter().partition(|a| a.tone != ActionTone::Destructive);
            for (i, group) in [plain, destructive].into_iter().enumerate() {
                if i > 0 && !group.is_empty() {
                    menu = menu.separator();
                }
                for a in group {
                    let run = a.run.clone();
                    let item = match a.tone {
                        ActionTone::Plain => PopupMenuItem::new(a.label.clone()).icon(a.icon.clone()),
                        ActionTone::Destructive => {
                            PopupMenuItem::new(a.label.clone()).icon(a.icon.clone()).destructive()
                        }
                        ActionTone::Warning => {
                            let color = cx.theme().status(StatusColor::Warning).text;
                            let label = a.label.clone();
                            PopupMenuItem::element(move |_, _| div().text_color(color).child(label.clone()))
                                .accessibility_label(a.label.clone())
                                .icon(a.icon.clone().text_color(color))
                        }
                    };
                    menu = menu.item(item.disabled(a.disabled).on_click(move |_, window, cx| run(window, cx)));
                }
            }
            menu
        })
        .into_any_element()
}
