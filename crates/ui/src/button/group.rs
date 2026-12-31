//! Related actions share edges but keep their own focus and activation.

use gpui::{prelude::FluentBuilder as _, *};
use smallvec::SmallVec;

use super::Button;
use crate::{ActiveTheme as _, LayoutDirection, Sizable, Size, menu::DropdownMenuPopover, style::BORDER_WIDTH};

/// A row or column of independent buttons. Tab visits each enabled button in order.
///
/// ```
/// use treen_ui::{Button, ButtonGroup};
///
/// let history = ButtonGroup::new()
///     .accessibility_label("History")
///     .outline()
///     .child(Button::new("undo").label("Undo"))
///     .child(Button::new("redo").label("Redo"));
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct ButtonGroup {
    id: ElementId,
    root: Div,
    items: SmallVec<[ButtonGroupItem; 3]>,
    label: Option<SharedString>,
    axis: Axis,
    size: Option<Size>,
    outline: bool,
}

/// Pass a [`Button`] or the result of [`dropdown_menu`](crate::DropdownMenu::dropdown_menu)
/// directly to [`ButtonGroup::child`].
pub enum ButtonGroupItem {
    /// An independent action.
    Button(Button),
    /// A button that opens a menu.
    Menu(DropdownMenuPopover<Button>),
}

impl From<Button> for ButtonGroupItem {
    fn from(button: Button) -> Self {
        Self::Button(button)
    }
}

impl From<DropdownMenuPopover<Button>> for ButtonGroupItem {
    fn from(menu: DropdownMenuPopover<Button>) -> Self {
        Self::Menu(menu)
    }
}

impl Default for ButtonGroup {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl ButtonGroup {
    /// Create a horizontal group scoped to this call site.
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: std::panic::Location::caller().into(),
            root: div().flex().flex_none(),
            items: SmallVec::new(),
            label: None,
            axis: Axis::Horizontal,
            size: None,
            outline: false,
        }
    }

    /// Give sibling groups built in a loop or a shared helper distinct IDs.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Name the group for assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Arrange the buttons in a row (default) or a column.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Apply [`Button::outline`] to each button, preserving its variant.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }

    /// Append an action or menu trigger.
    pub fn child(mut self, item: impl Into<ButtonGroupItem>) -> Self {
        self.items.push(item.into());
        self
    }

    /// Append actions in display order.
    pub fn children(mut self, items: impl IntoIterator<Item = impl Into<ButtonGroupItem>>) -> Self {
        self.items.extend(items.into_iter().map(Into::into));
        self
    }
}

impl Sizable for ButtonGroup {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = Some(size.into());
        self
    }
}

impl Styled for ButtonGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        self.root.style()
    }
}

impl RenderOnce for ButtonGroup {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.items.is_empty() {
            return Empty.into_any_element();
        }
        let vertical = self.axis == Axis::Vertical;
        let rtl = !vertical && LayoutDirection::global(cx).is_rtl();
        let root = self
            .root
            .id(self.id.clone())
            .role(Role::Group)
            .when_some(self.label, |group, label| group.aria_label(label))
            .when(vertical, |group| group.flex_col().items_stretch())
            .when(!vertical, |group| group.items_center())
            .when(rtl, |group| group.flex_row_reverse());
        let mut previous = None;
        for item in &mut self.items {
            let button = match item {
                ButtonGroupItem::Button(button) => button,
                ButtonGroupItem::Menu(menu) => &mut menu.trigger,
            };
            button.outline |= self.outline;
            if let Some(size) = self.size {
                button.size = size;
            }
            if vertical && button.style().size.width.is_none() {
                // Let an icon stretch to match a wider label without shrinking its hit target.
                let height = button.size.control_height(cx.theme());
                let style = button.style();
                style.size.width = Some(Length::Auto);
                style.min_size.width.get_or_insert(height.into());
            }
            if let Some(before) = previous {
                join(before, button, vertical, rtl);
            }
            previous = Some(button);
        }
        // Render directly under the group's ID so focus stays scoped without
        // storing a second copy of each button in the frame arena.
        window
            .with_id(self.id, |window| {
                root.children(self.items.into_iter().map(|item| match item {
                    ButtonGroupItem::Button(button) => RenderOnce::render(button, window, cx).into_any_element(),
                    ButtonGroupItem::Menu(menu) => RenderOnce::render(menu, window, cx).into_any_element(),
                }))
            })
            .into_any_element()
    }
}

fn join(before: &mut Button, after: &mut Button, vertical: bool, rtl: bool) {
    let shared = before.outline && after.outline;
    let gap = !before.outline && !after.outline;
    let a = before.style();
    let b = after.style();
    let zero = Some(px(0.).into());
    let (border, margin) = if vertical {
        a.corner_radii.bottom_left = zero;
        a.corner_radii.bottom_right = zero;
        b.corner_radii.top_left = zero;
        b.corner_radii.top_right = zero;
        (&mut b.border_widths.top, &mut b.margin.top)
    } else if rtl {
        a.corner_radii.top_left = zero;
        a.corner_radii.bottom_left = zero;
        b.corner_radii.top_right = zero;
        b.corner_radii.bottom_right = zero;
        (&mut b.border_widths.right, &mut b.margin.right)
    } else {
        a.corner_radii.top_right = zero;
        a.corner_radii.bottom_right = zero;
        b.corner_radii.top_left = zero;
        b.corner_radii.bottom_left = zero;
        (&mut b.border_widths.left, &mut b.margin.left)
    };
    if shared {
        *border = zero;
    } else if gap {
        *margin = Some(BORDER_WIDTH.into());
    }
}

#[cfg(test)]
mod tests;
