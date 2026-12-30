//! A panel attached to one edge of the window with a scrolling body.

mod slide;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::overlay::{ModalTitle, active_sheet, close, close_mark, dismiss, narrow_window};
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
/// Padding such as `.p_0()` or `.px(...)` replaces the outer inset of the
/// sections. Use `.gap(...)` to set the full space between adjacent sections.
/// The heading reserves room for the close button even with zero padding.
pub struct Sheet {
    side: SheetSide,
    pub(super) title: ModalTitle,
    children: Vec<AnyElement>,
    footer: Option<AnyElement>,
    pub(super) overlay_closable: bool,
    style: Option<Box<StyleRefinement>>,
}

impl Sheet {
    pub(super) fn new() -> Self {
        Self {
            side: SheetSide::default(),
            title: ModalTitle::default(),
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
        self.title.set_label(label.into());
        self
    }

    /// Set the heading at the top of the sheet.
    pub fn title(mut self, title: impl IntoElement + 'static) -> Self {
        self.title.set(title);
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

pub(super) fn draw(s: Sheet, id: usize, shown: f32, window: &Window, cx: &App) -> AnyElement {
    let side = s.side;
    let panel = panel(s, id, shown, window, cx).into_any_element();
    if shown >= 1. {
        return panel;
    }
    slide::Slide { panel, side, shown }.into_any()
}

pub(super) fn panel(s: Sheet, id: usize, shown: f32, window: &Window, cx: &App) -> Div {
    let theme = cx.theme();
    let space = theme.space();
    let full_width = matches!(s.side, SheetSide::Top | SheetSide::Bottom);
    let titled = s.title.element.is_some();
    let footed = s.footer.is_some();
    let has_body = !s.children.is_empty();
    let room = window.viewport_size();
    let top = crate::title_bar::caption_height(window);
    let available = (room.height - top).max(Pixels::ZERO);
    let panel = div()
        .relative()
        .min_w_0()
        .flex_none()
        .flex()
        .flex_col()
        .px(space.s16)
        .when(titled, |p| p.pt(space.s16))
        .when(footed || full_width, |p| p.pb(space.s16))
        .gap(space.s32);
    let panel = if full_width {
        panel.w_full().max_h(available).when(!titled, |panel| {
            // The absolutely positioned close button cannot size a content-height sheet.
            let minimum = space.s12 + theme.controls().sm.height + crate::style::BORDER_WIDTH;
            panel.min_h(minimum.min(available))
        })
    } else {
        let width = if narrow_window(window) {
            room.width * 0.75
        } else {
            treen_theme::CONTAINER_SM.to_pixels(window.rem_size())
        };
        panel.h(available).w(width).max_w((room.width - space.s32).max(width))
    };
    let mut panel = match s.side {
        SheetSide::Right => panel.border_l_1(),
        SheetSide::Left => panel.border_r_1(),
        SheetSide::Top => panel.border_b_1(),
        SheetSide::Bottom => panel.border_t_1(),
    }
    .border_color(theme.border)
    .bg(theme.popover)
    .text_color(theme.popover_foreground)
    .shadow_lg()
    .map(|panel| theme_shadow(panel, drop_shadow_color(theme).opacity(shown)))
    .when_some(s.style, |mut panel, style| {
        panel.style().refine(&style);
        panel
    });

    // Move the resolved insets into the sections so the body can scroll to the panel edge.
    let padding = Edges::<DefiniteLength>::from(std::mem::take(&mut panel.style().padding));
    let close = if let Some(title) = s.title.element {
        let first_line = rems(1.5).to_pixels(window.rem_size());
        let button_size = theme.controls().sm.height.min(first_line);
        let heading = Typography::h4(title)
            .flex_1()
            .min_w_0()
            .overflow_x_hidden()
            .line_height(first_line)
            .pl(padding.left);
        // Let layout resolve percentage insets before applying the button minimum.
        let reserved = div()
            .flex_none()
            .w(padding.right)
            .min_w(space.s32.max(button_size + space.s8))
            .h(first_line);
        panel = panel.child(
            div()
                .flex_none()
                .flex()
                .pt(padding.top)
                .when(!has_body && !footed, |d| d.pb(padding.bottom))
                .child(heading)
                .child(reserved),
        );
        // A percentage margin resolves against the same width as the heading's padding.
        close_mark(id, space.s8)
            .size(button_size)
            .mt(padding.top)
            .top((first_line - button_size) * 0.5)
    } else {
        close_mark(id, space.s12)
    };
    let panel = panel
        .children(has_body.then(|| {
            let relative_inset = (!titled && matches!(padding.top, DefiniteLength::Fraction(_)))
                || (!footed && matches!(padding.bottom, DefiniteLength::Fraction(_)));
            div()
                .w_full()
                .when(!titled, |d| d.pt(padding.top))
                .when(!footed, |d| d.pb(padding.bottom))
                .pl(padding.left)
                .pr(padding.right)
                .children(s.children)
                // Layout resolves percentage padding against width, but GPUI's scroll limit
                // uses height. Measure the padded content as a whole in that case.
                .when(relative_inset, |content| {
                    div().w_full().flex().flex_col().child(content.flex_none().min_h_full())
                })
                .id(("sheet-body", id))
                .flex_auto()
                .min_h_0()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
        }))
        .children(s.footer.map(|f| {
            div()
                .flex_none()
                .when(!has_body, |d| d.mt_auto())
                .when(!has_body && !titled, |d| d.pt(padding.top))
                .pb(padding.bottom)
                .pl(padding.left)
                .pr(padding.right)
                .child(f)
        }))
        // Keep the close button after the form controls in the tab order.
        .child(close)
        .occlude();
    match s.side {
        SheetSide::Left => panel.mt(top).mr_auto(),
        SheetSide::Right => panel.mt(top).ml_auto(),
        SheetSide::Top => panel.mt(top),
        SheetSide::Bottom => panel.mt_auto(),
    }
}
