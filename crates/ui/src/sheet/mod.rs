//! A panel attached to one edge of the window with a scrolling body.

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::overlay::{active_sheet, close, close_mark, dismiss, narrow_window, plain_text};
use crate::style::{drop_shadow_color, theme_shadow};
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

/// The window edge from which a sheet opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetSide {
    /// Full height, attached to the left.
    Left,
    /// Full height, attached to the right.
    #[default]
    Right,
    /// Full width, below the window caption.
    Top,
    /// Full width, attached to the bottom.
    Bottom,
}

/// A sheet opens from the right by default. Left and right sheets occupy 75%
/// of a narrow window, or 24 rem from 40 rem up. Top and bottom sheets fit
/// their contents. Use `.w(...)` or `.h(...)` to override the preferred size.
pub struct Sheet {
    side: SheetSide,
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
            side: SheetSide::default(),
            title: None,
            name: None,
            children: Vec::new(),
            footer: None,
            overlay_closable: true,
            style: None,
        }
    }

    /// Attach this sheet to a window edge.
    pub fn side(mut self, side: SheetSide) -> Self {
        self.side = side;
        self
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
    let available = (room.height - top).max(Pixels::ZERO);
    let full_width = matches!(s.side, SheetSide::Top | SheetSide::Bottom);
    let panel = div()
        .relative()
        .min_w_0()
        .flex_none()
        .flex()
        .flex_col()
        .gap(theme.space().s16);
    let panel = if full_width {
        panel.w_full().max_h(available)
    } else {
        let width = if narrow_window(window) {
            room.width * 0.75
        } else {
            treen_theme::CONTAINER_SM.to_pixels(window.rem_size())
        };
        panel
            .h(available)
            .w(width)
            .max_w((room.width - theme.space().s32).max(width))
    };
    let panel = match s.side {
        SheetSide::Right => panel.border_l_1(),
        SheetSide::Left => panel.border_r_1(),
        SheetSide::Top => panel.border_b_1(),
        SheetSide::Bottom => panel.border_t_1(),
    }
    .border_color(theme.border)
    .bg(theme.popover)
    .text_color(theme.popover_foreground)
    .shadow_lg()
    .map(|panel| theme_shadow(panel, drop_shadow_color(theme)))
    .when_some(s.style, |mut panel, style| {
        panel.style().refine(&style);
        panel
    })
    .children(s.title.map(|t| {
        Typography::h4(t)
            .flex_none()
            .line_height(rems(1.5))
            .p(theme.space().s16)
            // Reserve room for the close button.
            .pr(theme.space().s32)
    }))
    .child(
        div()
            .id(("sheet-body", id))
            .w_full()
            .flex_auto()
            .min_h_0()
            .when(full_width && s.footer.is_none(), |d| d.pb(theme.space().s16))
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .px(theme.space().s16)
            .children(s.children),
    )
    .children(s.footer.map(|f| div().flex_none().p(theme.space().s16).child(f)))
    .child(close_mark(id, theme.space().s12))
    .occlude()
    .opacity(shown);
    let travel = rems(2.5 * (1. - shown));
    match s.side {
        SheetSide::Left => panel.mt(top).mr_auto().right(travel),
        SheetSide::Right => panel.mt(top).ml_auto().left(travel),
        SheetSide::Top => panel.mt(top).bottom(travel),
        SheetSide::Bottom => panel.mt_auto().top(travel),
    }
}
