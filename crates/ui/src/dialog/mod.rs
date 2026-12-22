//! A dialog panel with an optional description, close button and footer.

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::overlay::{active_dialog, close, close_mark, dismiss, plain_text};
use crate::{ActiveTheme as _, Overlay, OverlayId, Typography};

/// Open a dialog and retain its ID to close it after an asynchronous action.
pub fn open_dialog(
    window: &mut Window,
    cx: &mut App,
    write: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
) -> OverlayId {
    Overlay::dialog(write).open(window, cx)
}

/// Close the topmost dialog or confirmation prompt.
pub fn close_dialog(window: &mut Window, cx: &mut App) {
    if let Some(id) = active_dialog(window, cx) {
        close(id, window, cx);
    }
}

/// Route a dialog's Cancel button through the same guard as Escape and the close icon.
pub fn cancel_dialog(window: &mut Window, cx: &mut App) {
    if let Some(id) = active_dialog(window, cx) {
        dismiss(id, window, cx);
    }
}

/// Return whether the window contains a dialog or confirmation prompt.
pub fn has_dialog(window: &Window, cx: &App) -> bool {
    active_dialog(window, cx).is_some()
}

pub(super) const DIALOG_WIDTH: f32 = 512.;

/// A modal panel with a title, scrollable body and optional footer. Use `.w(...)` to override its width.
pub struct Dialog {
    title: Option<AnyElement>,
    pub(super) name: Option<SharedString>,
    children: Vec<AnyElement>,
    footer: Option<AnyElement>,
    close_button: bool,
    pub(super) overlay_closable: bool,
    style: StyleRefinement,
}

impl Dialog {
    pub(super) fn new() -> Self {
        Self {
            title: None,
            name: None,
            children: Vec::new(),
            footer: None,
            close_button: true,
            overlay_closable: true,
            style: StyleRefinement::default(),
        }
    }

    /// Supply a name when the heading contains more than plain text.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.name = Some(label.into());
        self
    }

    /// Set the heading above the dialog content.
    pub fn title(mut self, title: impl IntoElement + 'static) -> Self {
        self.name = self.name.or_else(|| plain_text(&title));
        self.title = Some(title.into_any_element());
        self
    }

    /// Place actions below the scrolling content.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Show or hide the close button, which is visible by default.
    pub fn close_button(mut self, show: bool) -> Self {
        self.close_button = show;
        self
    }

    /// Allow backdrop clicks to request dismissal. Escape works independently of this setting.
    pub fn overlay_closable(mut self, closable: bool) -> Self {
        self.overlay_closable = closable;
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl FluentBuilder for Dialog {}

impl Styled for Dialog {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Muted supporting text below the dialog title.
#[derive(IntoElement, Default)]
#[must_use]
pub struct DialogDescription {
    children: Vec<AnyElement>,
}

impl DialogDescription {
    /// Create an empty description with muted text.
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for DialogDescription {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for DialogDescription {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div().text_color(cx.theme().muted_foreground).children(self.children)
    }
}

/// A row of right-aligned actions with spacing from the active theme.
#[derive(IntoElement, Default)]
#[must_use]
pub struct DialogFooter {
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl DialogFooter {
    /// Create an empty row for dialog actions.
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for DialogFooter {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}

impl Styled for DialogFooter {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for DialogFooter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_end()
            .gap(cx.theme().space().sm)
            .map(crate::overrides(&self.style))
            .children(self.children)
    }
}

/// Dialog content scrolls between a fixed heading and footer.
pub(super) struct Panel {
    pub(super) width: Pixels,
    pub(super) title: Option<AnyElement>,
    pub(super) description: Option<AnyElement>,
    pub(super) children: Vec<AnyElement>,
    pub(super) footer: Option<AnyElement>,
    pub(super) close: bool,
    pub(super) style: StyleRefinement,
}

/// The dialog `d` drawn.
pub(super) fn draw(d: Dialog, id: usize, window: &Window, cx: &App) -> Div {
    panel(
        Panel {
            width: px(DIALOG_WIDTH),
            title: d.title,
            description: None,
            children: d.children,
            footer: d.footer,
            close: d.close_button,
            style: d.style,
        },
        id,
        window,
        cx,
    )
}

/// A dialog's or a confirm's panel.
pub(super) fn panel(p: Panel, id: usize, window: &Window, cx: &App) -> Div {
    let theme = cx.theme();
    let room = window.viewport_size();
    let heading = (p.title.is_some() || p.description.is_some()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(theme.space().sm)
            // Reserve room for the close button.
            .when(p.close, |h| h.pr(theme.space().xl))
            .children(p.title.map(Typography::h4))
            .children(p.description.map(Typography::muted))
    });
    div()
        .relative()
        .w(p.width)
        .max_w(room.width - theme.space().xxl)
        .max_h(room.height - theme.space().xxl)
        .p(theme.space().lg)
        .flex()
        .flex_col()
        .gap(theme.space().lg)
        .overflow_hidden()
        .rounded(theme.radius().xl)
        .border_1()
        .border_color(theme.foreground.opacity(0.1))
        .bg(theme.background)
        .map(|mut panel| {
            panel.style().refine(&p.style);
            panel
        })
        .children(heading)
        .child(
            div()
                .id(("dialog-body", id))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .flex()
                .flex_col()
                .gap(theme.space().lg)
                .children(p.children),
        )
        .children(p.footer)
        .when(p.close, |d| d.child(close_mark(id, theme.space().sm)))
}
