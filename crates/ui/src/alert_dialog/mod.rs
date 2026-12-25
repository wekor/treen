//! A confirmation dialog with an optional cancel button and a configurable action.

use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::*;

use treen_theme::{CONTAINER_SM, CONTAINER_XS};

use crate::dialog::{DialogFooter, Panel, panel};
use crate::overlay::{active_dialog, close, dismiss, narrow_window};
use crate::{ActiveTheme as _, Button, ButtonVariant, ButtonVariants as _, Overlay, OverlayId, Typography, tr};

/// Open a confirmation dialog in the current window.
pub fn open_alert_dialog(
    window: &mut Window,
    cx: &mut App,
    write: impl Fn(AlertDialog, &mut Window, &mut App) -> AlertDialog + 'static,
) -> OverlayId {
    Overlay::alert_dialog(write).open(window, cx)
}

/// Both keyboard and pointer activation must refer to the dialog that's still open.
pub(crate) fn confirm(id: usize, on_ok: &OnOk, event: &ClickEvent, window: &mut Window, cx: &mut App) -> bool {
    active_dialog(window, cx) == Some(id) && on_ok(event, window, cx)
}

pub(super) type OnOk = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) -> bool>;

/// A modal prompt with a title, optional details and an action.
/// Defaults to 24 rem. Below 40 rem it fills the window up to 20 rem.
/// An explicit `.w(...)` keeps the same side margins as a regular dialog.
pub struct AlertDialog {
    style: StyleRefinement,
    pub(super) title: Option<SharedString>,
    description: Option<AnyElement>,
    children: Vec<AnyElement>,
    ok_text: SharedString,
    cancel_text: SharedString,
    show_cancel: bool,
    small: bool,
    ok_variant: ButtonVariant,
    pub(super) on_ok: OnOk,
}

impl AlertDialog {
    pub(super) fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            title: None,
            description: None,
            children: Vec::new(),
            ok_text: tr("common.ok").into(),
            cancel_text: tr("common.cancel").into(),
            show_cancel: false,
            small: false,
            ok_variant: ButtonVariant::Primary,
            on_ok: Rc::new(|_, _, _| true),
        }
    }

    /// Keep the 20 rem layout in wide windows and arrange actions side by side.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// Set the confirmation heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Add text or custom content below the title.
    pub fn description(mut self, description: impl IntoElement) -> Self {
        self.description = Some(description.into_any_element());
        self
    }

    /// Set the confirmation button label.
    pub fn ok_text(mut self, text: impl Into<SharedString>) -> Self {
        self.ok_text = text.into();
        self
    }

    /// Set the cancellation button label.
    pub fn cancel_text(mut self, text: impl Into<SharedString>) -> Self {
        self.cancel_text = text.into();
        self
    }

    /// Place Cancel before the action in the footer. Hidden by default.
    /// With no earlier focusable content, the first footer button receives focus.
    pub fn show_cancel(mut self, show: bool) -> Self {
        self.show_cancel = show;
        self
    }

    /// Style the action button. For destructive actions, consider enabling [`Self::show_cancel`].
    pub fn ok_variant(mut self, variant: ButtonVariant) -> Self {
        self.ok_variant = variant;
        self
    }

    /// Handle activation of the action button. Return `true` to close the dialog.
    pub fn on_ok(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static) -> Self {
        self.on_ok = Rc::new(f);
        self
    }
}

impl ParentElement for AlertDialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl FluentBuilder for AlertDialog {}

impl Styled for AlertDialog {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

pub(super) fn draw(mut a: AlertDialog, id: usize, window: &Window, cx: &App) -> Div {
    let narrow = narrow_window(window);
    let default_width = if narrow || a.small { CONTAINER_XS } else { CONTAINER_SM };
    // Let the default alert reach the window edges without overriding a caller's max width.
    if a.style.size.width.is_none() {
        a.style.max_size.width.get_or_insert(relative(1.).into());
    }
    let heading = (a.title.is_some() || a.description.is_some()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(cx.theme().space().s6)
            .when(narrow || a.small, |d| d.text_center())
            .children(a.title.map(|title| Typography::h4(title).line_height(rems(1.5))))
            .children(
                a.description
                    .map(|description| Typography::muted(description).line_height(rems(1.25))),
            )
            .into_any_element()
    });
    let on_ok = a.on_ok;
    let ok = Button::new(("alert-ok", id))
        .label(a.ok_text)
        .with_variant(a.ok_variant)
        .on_click(move |e, window, cx| {
            if confirm(id, &on_ok, e, window, cx) {
                close(id, window, cx);
            }
        });
    let cancel = a.show_cancel.then(|| {
        Button::new(("alert-cancel", id))
            .outline()
            .label(a.cancel_text)
            .on_click(move |_, window, cx| dismiss(id, window, cx))
    });
    let footer = DialogFooter::new()
        .when(a.small, |d| d.grid().grid_cols(2))
        .children(cancel)
        .child(ok);
    panel(
        Panel {
            width: default_width.to_pixels(window.rem_size()),
            heading,
            children: a.children,
            footer: Some(footer.into_any_element()),
            close: false,
            style: a.style,
        },
        id,
        window,
        cx,
    )
}
