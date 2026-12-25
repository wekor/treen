use super::{SectionStyle, Sidebar};
use crate::{ActiveTheme as _, ScrollableElement as _, Size};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use std::ops::Range;
use treen_base::{NavigationLayout, ScrollTarget, Transition};

pub(super) struct Group {
    pub(super) rows: Range<usize>,
    pub(super) style: SectionStyle,
}

pub(super) struct Layout {
    pub(super) rail: bool,
    pub(super) width: Pixels,
    spacing: Pixels,
    gap: DefiniteLength,
    heading_height: Pixels,
    row_height: Pixels,
    rem: Pixels,
    expansion: AnimationPhase,
    clip_opening: bool,
}

impl Layout {
    pub(super) fn new<B>(sidebar: &Sidebar<B>, window: &mut Window, cx: &mut App) -> Self {
        let rail = sidebar.collapsed;
        let expansion = Transition::new(cx.theme().motion_tokens().duration_panel).phase(
            (sidebar.id.clone(), "expansion"),
            !rail,
            window,
            cx,
        );
        let collapsed = Sidebar::collapsed_width(window, cx);
        let spacing = cx.theme().space().s8;
        let gap = sidebar
            .content_style
            .as_ref()
            .and_then(|style| style.gap.height)
            .unwrap_or(spacing.into());
        let row_height = Size::Medium.control_height(cx.theme());
        let heading_height = expansion.interpolate(px(0.), row_height).round();
        Self {
            rail,
            width: expansion.interpolate(collapsed, Sidebar::DEFAULT_WIDTH),
            spacing,
            gap,
            heading_height,
            row_height,
            rem: window.rem_size(),
            expansion,
            clip_opening: !rail && expansion.0 < 1. && sidebar.style.size.width.is_none(),
        }
    }

    // The title can change height without changing the focused row's scroll index.
    pub(super) fn heading_changed(&self, id: &ElementId, window: &mut Window) -> bool {
        window.with_global_id((id.clone(), "heading-height").into(), |id, w| {
            w.with_element_state(id, |last: Option<Pixels>, _| {
                (
                    last.is_some_and(|last| last != self.heading_height),
                    self.heading_height,
                )
            })
        })
    }

    fn section(&self) -> Div {
        // Clip the expanded layout instead of squeezing controls during opening.
        div().when(self.clip_opening, |d| d.min_w(Sidebar::DEFAULT_WIDTH))
    }

    pub(super) fn slot(&self, style: SectionStyle) -> Div {
        self.section()
            .flex_none()
            .flex()
            .flex_col()
            .p(self.spacing)
            .gap(self.spacing)
            .when_some(style, |d, style| d.map(crate::overrides(&style)))
    }

    pub(super) fn body(&self, content: impl IntoElement, scroll: impl Into<ScrollTarget>) -> Div {
        self.section()
            .relative()
            .flex_1()
            .min_h_0()
            .child(content)
            .vertical_scrollbar(scroll)
    }

    pub(super) fn heading(&self, label: SharedString, index: usize, cx: &App) -> Stateful<Div> {
        let theme = cx.theme();
        div()
            .id(("sidebar-heading", index))
            .role(Role::Heading)
            .aria_label(label.clone())
            .w_full()
            .h(self.heading_height)
            .flex_none()
            .opacity(self.expansion.0)
            .flex()
            .items_center()
            .px(theme.space().s8)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.sidebar_foreground.opacity(0.7))
            .truncate()
            .child(label)
    }

    fn scroll_heights(&self, style: &StyleRefinement) -> (Pixels, Pixels) {
        let pixels = |length: DefiniteLength| length.to_pixels(self.width.into(), self.rem);
        let margin = match style.margin.top {
            Some(Length::Definite(length)) => pixels(length),
            _ => px(0.),
        };
        let border = style.border_widths.top.unwrap_or_default().to_pixels(self.rem);
        let padding = pixels(style.padding.top.unwrap_or_default());
        let gap = pixels(style.gap.height.unwrap_or_default());
        (margin + border + padding + self.heading_height, gap + self.row_height)
    }

    pub(super) fn groups(&self, nav: NavigationLayout, groups: Vec<Group>, common: SectionStyle) -> Stateful<Div> {
        let NavigationLayout {
            mut root,
            rows,
            offsets,
        } = nav;
        let mut rows = rows.into_iter();
        let mut cursor = 0;
        let mut groups = groups.into_iter().peekable();
        while let Some(group) = groups.next() {
            let start = offsets[group.rows.start];
            let end = offsets[group.rows.end];
            root = root.children(rows.by_ref().take(start - cursor));
            let followed_by_items = groups.peek().map_or(offsets.len() - 1, |g| g.rows.start) > group.rows.end;
            let count = end - start;
            let mut section = div()
                .flex()
                .flex_col()
                .p(self.spacing)
                .when_some(common.as_deref(), |d, style| d.map(crate::overrides(style)))
                .when_some(group.style, |d, style| d.map(crate::overrides(&style)))
                .children(rows.by_ref().take(count));
            // ScrollHandle tracks only direct children. Reserve one slot for each
            // preceding row, then lay out the entire group from its original top.
            // Its last slot takes the remaining space, including bottom padding.
            let mut reserved = px(0.);
            if count > 1 {
                let (header, row) = self.scroll_heights(section.style());
                root = root
                    .child(div().when(start > 0, |d| d.mt(self.gap)).h(header))
                    .children((2..count).map(|_| div().h(row)));
                reserved = header + row * (count - 2) as f32;
            }
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .when(count == 1 && start > 0, |d| d.mt(self.gap))
                    .when(followed_by_items, |d| d.mb(self.gap))
                    .child(div().flex().flex_col().flex_none().mt(-reserved).child(section)),
            );
            cursor = end;
        }
        root.children(rows)
    }
}
