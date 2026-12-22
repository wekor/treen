//! A full-height side panel with a scrolling body.

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::overlay::{active_sheet, close, close_mark, dismiss, plain_text};
use crate::{ActiveTheme as _, Overlay, OverlayId, Typography};

/// Open a side sheet in the current window.
pub fn open_sheet(
    window: &mut Window,
    cx: &mut App,
    write: impl Fn(Sheet, &mut Window, &mut App) -> Sheet + 'static,
) -> OverlayId {
    Overlay::sheet(write).open(window, cx)
}

/// Remove the panel immediately. Closing never rebuilds the contents for an exit frame.
pub fn close_sheet(window: &mut Window, cx: &mut App) {
    if let Some(id) = active_sheet(window, cx) {
        close(id, window, cx);
    }
}

/// Request dismissal through the same cancellation handler as Escape and the close button.
pub fn cancel_sheet(window: &mut Window, cx: &mut App) {
    if let Some(id) = active_sheet(window, cx) {
        dismiss(id, window, cx);
    }
}

const SHEET_WIDTH: f32 = 384.;

/// A panel attached to the right edge of the window.
pub struct Sheet {
    title: Option<AnyElement>,
    pub(super) name: Option<SharedString>,
    children: Vec<AnyElement>,
    footer: Option<AnyElement>,
    pub(super) overlay_closable: bool,
    style: Option<Box<StyleRefinement>>,
}

impl Sheet {
    pub(super) fn new() -> Self {
        Self {
            title: None,
            name: None,
            children: Vec::new(),
            footer: None,
            overlay_closable: true,
            style: None,
        }
    }

    /// Supply a name when the heading contains more than plain text.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.name = Some(label.into());
        self
    }

    /// Set the heading at the top of the sheet.
    pub fn title(mut self, title: impl IntoElement + 'static) -> Self {
        self.name = self.name.or_else(|| plain_text(&title));
        self.title = Some(title.into_any_element());
        self
    }

    /// Set the preferred panel width in logical pixels.
    pub fn size(self, width: impl Into<Pixels>) -> Self {
        self.w(width.into())
    }

    /// Place actions below the scrolling content.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Allow backdrop clicks to request dismissal. Enabled by default.
    pub fn overlay_closable(mut self, closable: bool) -> Self {
        self.overlay_closable = closable;
        self
    }
}

impl ParentElement for Sheet {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl FluentBuilder for Sheet {}

impl Styled for Sheet {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }
}

pub(super) fn draw(s: Sheet, id: usize, shown: f32, window: &Window, cx: &App) -> Div {
    let theme = cx.theme();
    let room = window.viewport_size();
    let top = crate::title_bar::caption_height(window);
    let mut panel = div()
        .relative()
        .mt(top)
        .h(room.height - top)
        .w(px(SHEET_WIDTH))
        .max_w((room.width - theme.space().xxl).max(px(0.)))
        // The panel width is explicit. Its scroll contents never size the window.
        .min_w_0()
        .flex_none()
        .flex()
        .flex_col()
        .border_l_1()
        .border_color(theme.border)
        .bg(theme.background)
        .shadow(crate::style::large_shadow(crate::style::drop_shadow_color(theme)).into())
        .when_some(s.style, |mut panel, style| {
            panel.style().refine(&style);
            panel
        })
        .children(s.title.map(|t| {
            Typography::h4(t)
                .multiline()
                .p(theme.space().lg)
                // Reserve room for the close button.
                .pr(theme.space().xxl)
        }))
        .child(
            div()
                .id(("sheet-body", id))
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .px(theme.space().lg)
                .children(s.children),
        )
        .children(s.footer.map(|f| div().p(theme.space().lg).child(f)))
        .child(close_mark(id, theme.space().md));

    // Let GPUI resolve the width constraints once. A relative inset on the inner
    // panel then travels exactly one laid-out panel width, including on resize.
    let mut slot = div().flex_none();
    slot.style().size.width = panel.style().size.width.take();
    slot.style().min_size.width = panel.style().min_size.width.take();
    slot.style().max_size.width = panel.style().max_size.width.take();
    slot.child(panel.w_full().left(relative(1. - shown)).occlude())
}
