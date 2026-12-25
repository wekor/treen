//! A dialog panel with an optional description, close button and footer.

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::overlay::{active_dialog, close, close_mark, dismiss, narrow_window, plain_text};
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

/// A modal panel with a title, scrollable body and optional footer.
/// Defaults to 24 rem. Below 40 rem it fills the window with 1 rem on each side.
/// Override the preferred width with `.w(...)`.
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

/// A row of dialog actions. Actions stack in reverse order in narrow windows.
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .flex()
            .when_else(
                narrow_window(window),
                |d| d.flex_col_reverse().items_stretch(),
                |d| d.items_center().justify_end(),
            )
            .gap(cx.theme().space().s8)
            .map(crate::overrides(&self.style))
            .children(self.children)
    }
}

/// Dialog content scrolls between a fixed heading and footer.
pub(super) struct Panel {
    pub(super) width: Pixels,
    pub(super) heading: Option<AnyElement>,
    pub(super) children: Vec<AnyElement>,
    pub(super) footer: Option<AnyElement>,
    pub(super) close: bool,
    pub(super) style: StyleRefinement,
}

/// The dialog `d` drawn.
pub(super) fn draw(d: Dialog, id: usize, window: &Window, cx: &App) -> Div {
    let width = if narrow_window(window) {
        window.viewport_size().width
    } else {
        treen_theme::CONTAINER_SM.to_pixels(window.rem_size())
    };
    panel(
        Panel {
            width,
            heading: d.title.map(|title| {
                Typography::h4(title)
                    .when(d.close_button, |h| h.pr(cx.theme().space().s24))
                    .into_any_element()
            }),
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
    div()
        .relative()
        .w(p.width)
        .max_w((room.width - rems(2.).to_pixels(window.rem_size())).max(Pixels::ZERO))
        .max_h((room.height - theme.space().s32).max(Pixels::ZERO))
        .p(theme.space().s16)
        .flex()
        .flex_col()
        .gap(theme.space().s16)
        .overflow_hidden()
        .rounded(theme.radius().r14)
        .shadow(vec![crate::style::surface_ring(cx)])
        .bg(theme.popover)
        .text_color(theme.popover_foreground)
        .map(|mut panel| {
            panel.style().refine(&p.style);
            panel
        })
        .children(p.heading)
        .children((!p.children.is_empty()).then(|| {
            let metrics = theme.metrics();
            let halo = metrics
                .focus_halo_width
                .max(metrics.invalid_halo_width)
                .ceil()
                .min(theme.space().s16);
            div()
                .id(("dialog-body", id))
                .flex_1()
                .min_h_0()
                // Extend the scroll mask into the gap without moving the fields.
                .m(-halo)
                .p(halo)
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .flex()
                .flex_col()
                .gap(theme.space().s16)
                .children(p.children)
        }))
        .children(p.footer)
        .when(p.close, |d| d.child(close_mark(id, theme.space().s8)))
}
