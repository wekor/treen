//! Buttons compose labels, icons and loading indicators on a shared pressable.

mod copy;
mod group;
mod variant;
mod view;

use crate::{Icon, Sizable, Size};
use gpui::*;
pub use group::{ButtonGroup, ButtonGroupItem};
use treen_base::Pressable;
pub use variant::{ButtonColors, ButtonVariant, ButtonVariants, LinkColor};

/// A pressable action with optional text, icon and loading feedback.
#[derive(IntoElement)]
#[must_use]
pub struct Button {
    base: Pressable,
    variant: ButtonVariant,
    colors: variant::ColorSource,
    outline: bool,
    size: Size,
    label: Option<SharedString>,
    icon: Option<Icon>,
    children: Vec<AnyElement>,
    loading: bool,
    disabled: bool,
    selected: bool,
    compact: bool,
    dropdown_caret: bool,
    styled: bool,
    tooltip: Option<SharedString>,
    /// An explicit accessible name takes precedence over the label and tooltip.
    a11y_name: Option<SharedString>,
}

impl Button {
    /// Create a button with a stable interaction ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            base: Pressable::new(id).preserve_focus_on_press(),
            variant: ButtonVariant::Default,
            colors: variant::ColorSource::Variant,
            outline: false,
            size: Size::Medium,
            label: None,
            icon: None,
            children: Vec::new(),
            loading: false,
            disabled: false,
            selected: false,
            compact: false,
            dropdown_caret: false,
            styled: false,
            tooltip: None,
            a11y_name: None,
        }
    }

    /// The button's text and default accessible name. Custom children follow this label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Show a monochrome icon before the label. Loading replaces this icon with a spinner.
    /// For a full-color image, add [`gpui::img`] via [`ParentElement::child`].
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Keep the control height and make room for a label in a fixed-width grid.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Show a spinner and block both pointer and keyboard activation until the action completes.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Show a hint on hover or keyboard focus and use it as a fallback accessible name.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Choose the edge of the button for its pointer hint in a Treen window.
    /// GPUI moves the hint to the opposite edge when it fits better there.
    pub fn tooltip_placement(mut self, placement: Anchor) -> Self {
        self.base = self.base.tooltip_placement(placement);
        self
    }

    /// Override the name announced by assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.a11y_name = Some(label.into());
        self
    }

    /// Show a trailing caret to indicate that the button opens a menu.
    pub fn dropdown_caret(mut self, caret: bool) -> Self {
        self.dropdown_caret = caret;
        self
    }

    /// Handle activation by pointer, keyboard or assistive technology.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.base = self.base.on_click(handler);
        self
    }

    /// Block activation and apply the disabled appearance.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keep the trigger highlighted while its menu is open.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub(super) fn trigger_focus(&mut self, window: &mut Window, cx: &mut App) -> &FocusHandle {
        self.base.focus_handle(window, cx)
    }

    pub(super) fn is_disabled(&self) -> bool {
        self.disabled || self.loading
    }

    /// Return the selected state supplied by the caller.
    pub fn is_selected(&self) -> bool {
        self.selected
    }
}

impl Sizable for Button {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        self.styled = true;
        self.base.style()
    }
}

impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl InteractiveElement for Button {
    fn interactivity(&mut self) -> &mut Interactivity {
        // Callers can also edit Interactivity::base_style directly.
        self.styled = true;
        self.base.interactivity()
    }

    fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.base = self.base.track_focus(handle);
        self
    }

    fn tab_index(mut self, index: isize) -> Self {
        self.base = self.base.tab_index(index);
        self
    }

    fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.base = self.base.tab_stop(tab_stop);
        self
    }
}

impl StatefulInteractiveElement for Button {
    fn tooltip(mut self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.base = self.base.tooltip(build);
        self
    }

    fn tooltip_show_delay(mut self, delay: std::time::Duration) -> Self {
        self.base = self.base.tooltip_show_delay(delay);
        self
    }

    fn on_click(self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Button::on_click(self, handler)
    }
}

#[cfg(test)]
mod tests;
