//! A confirmation dialog with an optional cancel button and a configurable action.

use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::dialog::{DIALOG_WIDTH, DialogFooter, Panel, panel};
use crate::overlay::{active_dialog, close, dismiss};
use crate::{Button, ButtonVariant, ButtonVariants as _, Overlay, OverlayId, tr};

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
pub struct AlertDialog {
    width: Pixels,
    pub(super) title: Option<SharedString>,
    description: Option<AnyElement>,
    children: Vec<AnyElement>,
    ok_text: SharedString,
    cancel_text: SharedString,
    show_cancel: bool,
    ok_variant: ButtonVariant,
    pub(super) on_ok: OnOk,
}

impl AlertDialog {
    pub(super) fn new() -> Self {
        Self {
            width: px(DIALOG_WIDTH),
            title: None,
            description: None,
            children: Vec::new(),
            ok_text: tr("common.ok").into(),
            cancel_text: tr("common.cancel").into(),
            show_cancel: false,
            ok_variant: ButtonVariant::Primary,
            on_ok: Rc::new(|_, _, _| true),
        }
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

    /// Set the preferred panel width.
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into();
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

pub(super) fn draw(a: AlertDialog, id: usize, window: &Window, cx: &App) -> Div {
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
    panel(
        Panel {
            width: a.width,
            title: a.title.map(IntoElement::into_any_element),
            description: a.description,
            children: a.children,
            footer: Some(DialogFooter::new().children(cancel).child(ok).into_any_element()),
            close: false,
            style: StyleRefinement::default(),
        },
        id,
        window,
        cx,
    )
}
