//! Themed cards with a cover, a heading, content and independent actions.

use std::{cell::Cell, rc::Rc};

use crate::style::{SectionStyle, refine_section, surface_ring};
use crate::{ActiveTheme as _, LayoutDirection};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::{ClickHandlers, Pressable};

type Cover = Box<dyn FnOnce(Pixels, Pixels) -> AnyElement>;

enum Caption {
    Text(SharedString),
    Custom(AnyElement),
}

impl Caption {
    fn text(&self) -> Option<SharedString> {
        match self {
            Self::Text(text) => Some(text.clone()),
            Self::Custom(_) => None,
        }
    }

    fn render(self, id: &'static str) -> AnyElement {
        match self {
            Self::Text(text) => text!(id = id, text).into_any_element(),
            Self::Custom(element) => element,
        }
    }
}

/// A surface with a heading, arbitrary body children and a footer.
/// The default outline is outside the card. An explicit border counts toward the inset.
/// Use [`Self::small`] for a denser layout or [`Self::spacing`] to change only the spacing.
/// [`Self::header_style`], [`Self::content_style`] and [`Self::footer_style`]
/// override the card's padding for individual sections. Use `.gap_0()` on
/// the card to remove the space between sections.
/// The card resists shrinking in a flex parent. Use `.flex_shrink_1()` to
/// allow it to shrink. With a bounded height, the body fills the remaining space.
/// Flex direction and alignment on the card apply to its sections. Use
/// `.content_style(|s| s.flex_row().items_center())` to arrange body children.
/// Only cards with an [activation handler](Self::on_click) receive keyboard focus.
///
/// ```
/// use gpui::ParentElement;
/// use treen_ui::{Button, Card};
///
/// let report = Card::new()
///     .title("Weekly report")
///     .description("Ready for review")
///     .child("Three changes")
///     .footer(Button::new("view").label("View"));
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Card {
    id: ElementId,
    small: bool,
    spacing: Option<Pixels>,
    direction: Option<LayoutDirection>,
    cover: Option<Cover>,
    title: Option<Caption>,
    description: Option<Caption>,
    action: Option<AnyElement>,
    header_style: SectionStyle,
    children: Vec<AnyElement>,
    content_style: SectionStyle,
    footer: Option<AnyElement>,
    footer_style: SectionStyle,
    label: Option<SharedString>,
    clicks: ClickHandlers,
    style: StyleRefinement,
}

impl Default for Card {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl Card {
    /// Create a vertical card scoped to this call site.
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: std::panic::Location::caller().into(),
            small: false,
            spacing: None,
            direction: None,
            cover: None,
            title: None,
            description: None,
            action: None,
            header_style: None,
            children: Vec::new(),
            content_style: None,
            footer: None,
            footer_style: None,
            label: None,
            clicks: ClickHandlers::default(),
            style: StyleRefinement::default(),
        }
    }

    /// Assign a stable ID when creating sibling cards in a loop or shared builder.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Use a smaller title and tighter default spacing.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// Set the inset and section gap without changing the title size.
    /// Explicit padding and gap styles take precedence.
    pub fn spacing(mut self, spacing: Pixels) -> Self {
        self.spacing = Some(spacing);
        self
    }

    /// Override the application's layout direction for this card.
    pub fn direction(mut self, direction: LayoutDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Place a full-width image or banner inside the border, matching its top corners.
    /// Set the height and object fit on the image, e.g. `img("cover.png").h(px(120.)).object_fit(ObjectFit::Cover)`.
    pub fn cover(mut self, cover: impl IntoElement + Styled + 'static) -> Self {
        self.cover = Some(Box::new(move |left, right| {
            cover.w_full().rounded_tl(left).rounded_tr(right).into_any_element()
        }));
        self
    }

    /// Set the heading and default accessible name of a clickable card.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(Caption::Text(title.into()));
        self
    }

    /// Replace the heading with a custom element. Give clickable cards an
    /// [accessible name](Self::accessibility_label) when using a custom heading.
    pub fn title_slot(mut self, title: impl IntoElement) -> Self {
        self.title = Some(Caption::Custom(title.into_any_element()));
        self
    }

    /// Set the supporting text and accessible description of a clickable card.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(Caption::Text(description.into()));
        self
    }

    /// Replace the supporting text with custom content below the heading.
    pub fn description_slot(mut self, description: impl IntoElement) -> Self {
        self.description = Some(Caption::Custom(description.into_any_element()));
        self
    }

    /// Place an independent control at the trailing edge of the header.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    /// Style the full-width row containing the title, description and action.
    /// Use `.header_style(|s| s.border_b_1())` for a divider below the heading.
    /// Set `.pb(...)` to adjust the space above the divider.
    pub fn header_style(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        refine_section(&mut self.header_style, style);
        self
    }

    /// Style the column containing all body children. Use `.px_0()` for a
    /// full-width table or `.pr_0()` to bring a scrollbar to the right edge.
    pub fn content_style(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        refine_section(&mut self.content_style, style);
        self
    }

    /// Align independent controls to the trailing edge below the body on the same background.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Style the full-width footer without changing the body or heading.
    /// The card's gap separates the footer from the preceding section.
    pub fn footer_style(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        refine_section(&mut self.footer_style, style);
        self
    }

    /// Name a clickable card with a custom body or override its title for screen readers.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Activate the card with a click, Enter or Space. Handlers run in registration order.
    /// Header actions, footer content and body buttons stay independent. Custom interactive
    /// body elements can claim a primary press with [`Window::prevent_default`] on mouse down.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.clicks.push(handler);
        self
    }

    fn layout<E: Styled + ParentElement + IntoElement>(
        mut self,
        root: E,
        interactive: bool,
        window: &Window,
        cx: &App,
    ) -> E {
        let theme = cx.theme();
        let body = theme.font().body();
        let space = theme.space();
        let direction = self.direction.unwrap_or_else(|| LayoutDirection::global(cx));
        let inset = self.spacing.unwrap_or(if self.small { space.s12 } else { space.s16 });
        let rem = window.rem_size();
        if self.style.border_color.is_some() && !self.style.border_widths.is_some() {
            self.style = self.style.border_1();
        }
        let border = Edges::<AbsoluteLength>::default()
            .refined(self.style.border_widths.clone())
            .to_pixels(rem);
        // Put the inset inside each section so backgrounds and rules reach the frame.
        let padding = border
            .map(|width| DefiniteLength::from((inset - *width).max(Pixels::ZERO)))
            .refined(std::mem::take(&mut self.style.padding));
        // Resolve the outer layers before the entrance, keeping explicit style overrides last.
        let has_border = self.style.border_widths.is_some();
        let shadow = self
            .style
            .box_shadow
            .take()
            .or_else(|| (!has_border).then(|| vec![surface_ring(cx)]));
        let mut root = root
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(inset)
            .overflow_hidden()
            .rounded(theme.radius().r14)
            .bg(theme.card)
            .text_color(theme.card_foreground)
            .text_size(body.text_size())
            .line_height(relative(body.line_height))
            .when(self.direction.is_some() || direction.is_rtl(), |d| {
                d.text_align(direction.text_align())
            })
            .when(has_border, |card| card.border_color(theme.border))
            .when_some(shadow, Styled::shadow)
            .map(|card| crate::rise_in(card, window, cx))
            .map(crate::overrides(&self.style));

        let has_cover = self.cover.is_some();
        if let Some(cover) = self.cover {
            let radii = Corners::<AbsoluteLength>::from(root.style().corner_radii.clone()).to_pixels(rem);
            let inner = |radius: Pixels, side| (radius - border.top.max(side)).max(Pixels::ZERO);
            // A flex column respects the image's requested height even when its aspect ratio differs.
            let banner = crate::v_flex().overflow_hidden().child(cover(
                inner(radii.top_left, border.left),
                inner(radii.top_right, border.right),
            ));
            root = root.child(banner);
        }

        let labels = (self.title.is_some() || self.description.is_some()).then(|| {
            let title = theme.typography().h4;
            let size = if self.small {
                body.text_size()
            } else {
                title.text_size()
            };
            crate::v_flex()
                .min_w_0()
                .gap(space.s4)
                .when_some(self.title, |d, title_content| {
                    d.child(
                        div()
                            .text_size(size)
                            .font_weight(title.weight)
                            .line_height(relative(title.line_height.max(theme.typography().leading_snug)))
                            .child(title_content.render("card-title")),
                    )
                })
                .when_some(self.description, |d, description| {
                    d.child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child(description.render("card-description")),
                    )
                })
        });
        let header = if let Some(action) = self.action {
            let action = crate::h_flex().flex_none().child(action).when(interactive, |d| {
                d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            });
            Some(
                div()
                    .flex()
                    .items_start()
                    .justify_end()
                    .when(direction.is_rtl(), |d| d.flex_row_reverse().justify_start())
                    .gap(space.s4)
                    .children(labels.map(|d| d.flex_1()))
                    .child(action),
            )
        } else {
            labels
        };

        let has_header = header.is_some();
        let has_content = !self.children.is_empty();
        let has_footer = self.footer.is_some();
        if !has_header && !has_content && !has_footer {
            // An empty card still reserves its inset. A lone cover reaches the top and sides.
            return root
                .when(!has_cover, |d| d.pt(padding.top).pl(padding.left).pr(padding.right))
                .pb(padding.bottom);
        }

        let section = |d: Div, style: SectionStyle, first: bool, last: bool| {
            d.pl(padding.left)
                .pr(padding.right)
                .when(first && !has_cover, |d| d.pt(padding.top))
                .when(last, |d| d.pb(padding.bottom))
                .when_some(style, |d, style| {
                    d.border_color(theme.border).map(crate::overrides(&style))
                })
        };
        let has_rule = |width: Option<AbsoluteLength>| width.is_some_and(|v| v.to_pixels(rem) > Pixels::ZERO);
        if let Some(header) = header {
            let ruled = self
                .header_style
                .as_ref()
                .is_some_and(|s| has_rule(s.border_widths.bottom));
            let header = header.flex_none().when(ruled, |d| d.pb(inset));
            root = root.child(section(header, self.header_style, true, !has_content && !has_footer));
        }
        if has_content {
            let mut content = crate::v_flex().flex_auto().min_w_0().min_h_0().children(self.children);
            content.style().gap = root.style().gap.clone();
            root = root.child(section(content, self.content_style, !has_header, !has_footer));
        }
        if let Some(footer) = self.footer {
            let row = crate::h_flex()
                .flex_none()
                .when(!direction.is_rtl(), |row| row.justify_end())
                .child(footer)
                .when(interactive, isolate_footer);
            root = root.child(section(row, self.footer_style, !has_header && !has_content, true));
        }
        root
    }
}

// Measuring the direct child preserves percentage widths and leaves the rest of the row clickable.
fn isolate_footer(row: Div) -> Div {
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let measured = bounds.clone();
    row.on_children_prepainted(move |children, _, _| measured.set(children[0]))
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            if bounds.get().contains(&event.position) {
                cx.stop_propagation();
            }
        })
}

impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Card {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}

impl RenderOnce for Card {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        if !self.clicks.is_empty() {
            let label = self
                .label
                .take()
                .or_else(|| self.title.as_ref().and_then(Caption::text));
            let description = self.description.as_ref().and_then(Caption::text);
            let clicks = std::mem::take(&mut self.clicks);
            let control = if self.children.is_empty()
                && self.action.is_none()
                && self.footer.is_none()
                && self.cover.is_none()
                && !matches!(self.title, Some(Caption::Custom(_)))
                && !matches!(self.description, Some(Caption::Custom(_)))
            {
                Pressable::with_clicks(id, clicks)
            } else {
                Pressable::container(id, clicks)
            };
            let root = control
                .cursor_pointer()
                .focus_visible(|s| s.shadow(crate::focus_ring(cx)))
                .when_some(label, |root, label| root.accessibility_label(label))
                .when_some(description, |root, text| root.aria_description(text));
            RenderOnce::render(self.layout(root, true, window, cx), window, cx).into_any_element()
        } else {
            self.layout(div().id(id), false, window, cx).into_any_element()
        }
    }
}

#[cfg(test)]
mod tests;
