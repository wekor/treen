//! Shared type scale and text helpers.

mod inline;
#[cfg(test)]
mod selectable_tests;
mod span;

use gpui::*;
use smallvec::{SmallVec, smallvec};
use std::{ops::Range, panic::Location};

use crate::{ActiveTheme as _, Tooltip, menu::PopupMenu};
pub(crate) use inline::button_label;
pub(crate) use span::single_line_label;

enum Variant {
    H1,
    H2,
    H3,
    H4,
    Body,
    Small,
    Code,
}

/// Resolve the type scale at render time so a theme change also updates existing views.
/// Children supply their own accessibility information. Use [`Self::selectable`], [`text_label`] or
/// `gpui::text!` for text that should be read independently.
#[derive(IntoElement)]
#[must_use]
pub struct Typography {
    variant: Variant,
    heading: Option<(ElementId, usize, SharedString)>,
    muted: bool,
    multiline: bool,
    selection: Option<&'static Location<'static>>,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    style: Option<Box<StyleRefinement>>,
    children: SmallVec<[AnyElement; 1]>,
}

impl Typography {
    fn new(variant: Variant, text: impl IntoElement) -> Self {
        Self {
            variant,
            heading: None,
            muted: false,
            multiline: false,
            selection: None,
            highlights: Vec::new(),
            style: None,
            children: smallvec![text.into_any_element()],
        }
    }

    /// Create a named document heading. Deeper levels use the fourth-level visual style.
    /// Use the style-only constructors for titles already named by a parent control.
    pub fn heading(id: impl Into<ElementId>, level: usize, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        let level = level.max(1);
        let variant = match level {
            1 => Variant::H1,
            2 => Variant::H2,
            3 => Variant::H3,
            _ => Variant::H4,
        };
        let mut heading = Self::new(variant, text.clone());
        heading.heading = Some((id.into(), level, text));
        heading
    }

    /// Use the first-level heading style.
    pub fn h1(text: impl IntoElement) -> Self {
        Self::new(Variant::H1, text)
    }

    /// Use the second-level heading style.
    pub fn h2(text: impl IntoElement) -> Self {
        Self::new(Variant::H2, text)
    }

    /// Use the third-level heading style.
    pub fn h3(text: impl IntoElement) -> Self {
        Self::new(Variant::H3, text)
    }

    /// Use the fourth-level heading style.
    pub fn h4(text: impl IntoElement) -> Self {
        Self::new(Variant::H4, text)
    }

    /// Use the body text style.
    pub fn body(text: impl IntoElement) -> Self {
        Self::new(Variant::Body, text)
    }

    /// Use the small text style.
    pub fn small(text: impl IntoElement) -> Self {
        Self::new(Variant::Small, text)
    }

    /// Muted body text. Use [`Self::with_muted_color`] on other type styles.
    pub fn muted(text: impl IntoElement) -> Self {
        Self::body(text).with_muted_color()
    }

    /// Display inline code in monospace with body text metrics and a compact, muted background.
    /// For a source panel with its own background, use [`Self::body`] with the theme's mono font.
    pub fn code(text: impl IntoElement) -> Self {
        Self::new(Variant::Code, text)
    }

    /// Enable selection and copying of the string or [`Text`] passed to the constructor.
    /// Other elements and additional children keep their own interactions. Off by default.
    ///
    /// Double-click and drag by word, triple-click and drag by logical line, or
    /// Shift-click to extend from the original anchor. Drag near the top or bottom
    /// of a scroll viewport to reveal more text.
    ///
    /// Blocks in the same area copy in paint order, separated by newlines. Sidebars,
    /// dialogs, sheets and popovers each keep their selection inside the panel.
    /// Select All stays local to the focused block.
    ///
    /// The text ID or the call site identifies the block. In a loop, give each row a stable
    /// parent ID or use `text!(id = row_id, code)`.
    ///
    /// ```no_run
    /// use treen_ui::Typography;
    ///
    /// let code = "cargo test --workspace";
    /// let example = Typography::code(code).selectable(true);
    /// ```
    #[track_caller]
    pub fn selectable(mut self, enabled: bool) -> Self {
        self.selection = enabled.then_some(Location::caller());
        self
    }

    /// Highlight sorted, non-overlapping UTF-8 byte ranges of the original string or [`Text`].
    /// Selection copies the original text regardless of these styles.
    pub fn with_highlights(mut self, highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>) -> Self {
        self.highlights = highlights.into_iter().collect();
        self
    }

    /// Keep the chosen size, for example a small file size or a timestamp.
    pub fn with_muted_color(mut self) -> Self {
        self.muted = true;
        self
    }

    /// Use body leading for headings that may span multiple lines, such as long file names.
    pub fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }
}

impl Styled for Typography {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }
}

impl ParentElement for Typography {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Typography {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let scale = theme.typography();
        let code = matches!(self.variant, Variant::Code);
        let metrics = match self.variant {
            Variant::H1 => scale.h1,
            Variant::H2 => scale.h2,
            Variant::H3 => scale.h3,
            Variant::H4 => scale.h4,
            Variant::Small => scale.small,
            Variant::Body | Variant::Code => theme.font().body(),
        };
        let leading = if self.multiline {
            metrics.line_height.max(theme.font().body().line_height)
        } else {
            metrics.line_height
        };
        let text = TextStyleRefinement {
            font_size: Some(metrics.text_size().into()),
            font_weight: Some(metrics.weight),
            line_height: Some(relative(leading)),
            color: self.muted.then_some(theme.muted_foreground),
            font_family: code.then(|| theme.font().mono.clone()),
            ..Default::default()
        };
        let mut children = self.children;
        let mut needs_code_background = code;
        let standalone = self.heading.is_none() && self.style.is_none() && children.len() == 1;
        if (standalone || self.selection.is_some() || !self.highlights.is_empty())
            && let Some(source) = span::plain_text(&mut children[0])
        {
            // Plain and selectable text share one set of glyphs and line breaks.
            // Keep the full container for clipping, mixed runs and hard breaks.
            let inline = (standalone && self.highlights.is_empty() && !source.text().contains('\n'))
                .then(|| window.text_style())
                .filter(|style| style.text_overflow.is_none() && style.line_clamp.is_none())
                .map(|mut style| {
                    style.refine(&text);
                    inline::Metrics::new(source.text(), code, style, window)
                });
            if let Some(location) = self.selection {
                let id = source.id().cloned().unwrap_or_else(|| location.into());
                if let Some(inline) = inline {
                    return inline.selectable(source, id, window, cx);
                }
                let mut block = selectable_text(id, source.text().clone()).with_highlights(self.highlights);
                block.code = code;
                needs_code_background = false;
                if standalone && !code {
                    return block.render_block(text, window, cx).into_any_element();
                }
                // Keep the selection in the same GPUI namespace when a
                // sibling appears. Named headings provide their own scope.
                children[0] = if self.heading.is_some() {
                    block.into_any_element()
                } else {
                    block
                        .render_block(TextStyleRefinement::default(), window, cx)
                        .into_any_element()
                };
            } else if !self.highlights.is_empty() {
                let label = StyledText::new(source.text().clone()).with_highlights(self.highlights);
                children[0] = match source.id() {
                    Some(id) => div()
                        .id(id.clone())
                        .role(Role::Label)
                        .aria_value(source.text().clone())
                        .child(label)
                        .into_any_element(),
                    None => label.into_any_element(),
                };
            } else if let Some(inline) = inline {
                return inline.label(source, window, cx);
            } else if !code {
                return span::plain(children.remove(0), text);
            }
        }
        let mut root = if code {
            // Keep the background on the code even when its row stretches or has a trailing action.
            let mut content = children.remove(0);
            if needs_code_background {
                let theme = cx.theme();
                content = div()
                    .min_w_0()
                    .px(theme.space().s4)
                    .rounded(theme.radius().r6)
                    .bg(theme.muted)
                    .child(content)
                    .into_any_element();
            }
            if standalone {
                return span::inline_code(content, text);
            }
            div().flex().items_start().child(content)
        } else {
            div()
        };
        root = root.children(children);
        *root.text_style() = text;
        if let Some(style) = self.style {
            root.style().refine(&style);
        }
        match self.heading {
            Some((id, level, text)) => root
                .id(id)
                .role(Role::Heading)
                .aria_level(level)
                .aria_label(text)
                .into_any_element(),
            None => root.into_any_element(),
        }
    }
}

/// Allow a paragraph to shrink within a flex row.
pub fn phrases(text: &str) -> Div {
    div().min_w_0().child(text.to_string())
}

/// A table cell with nothing to show.
pub fn dash(cx: &App) -> AnyElement {
    div()
        .text_color(cx.theme().muted_foreground)
        .child("—")
        .into_any_element()
}

/// Nothing lost: a dash lighter than the figures around it.
pub fn faint_dash(cx: &App) -> AnyElement {
    div()
        .text_color(cx.theme().strong_border())
        .child("—")
        .into_any_element()
}

/// A text element for a serial number, batch, code or path in the theme's monospace font.
pub fn mono(text: impl Into<SharedString>, cx: &App) -> Div {
    div().font_family(cx.theme().font().mono.clone()).child(text.into())
}

/// Visible text with the same value exposed to assistive technology.
/// Its id need only be unique among siblings.
pub fn text_label(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    div().id(id).role(Role::Label).aria_value(text.clone()).child(text)
}

/// Read-only text with its own selection, Copy and Select All menu, and platform shortcuts.
/// Give each block a stable ID unique among siblings. It inherits the surrounding typography.
/// Double-click a word, triple-click a line or drag across wrapped rows within this block.
/// When an ellipsis hides part of the text, use Select All followed by Copy for the full value.
///
/// ```no_run
/// use treen_ui::selectable_text;
///
/// let paragraph = selectable_text("summary", "Three batches are ready for review.");
/// ```
pub fn selectable_text(id: impl Into<ElementId>, text: impl Into<SharedString>) -> SelectableText {
    SelectableText {
        id: id.into(),
        text: text.into(),
        code: false,
        highlights: Vec::new(),
    }
}

/// A read-only text block created by [`selectable_text`].
#[derive(IntoElement)]
#[must_use]
pub struct SelectableText {
    code: bool,
    id: ElementId,
    text: SharedString,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
}

impl SelectableText {
    /// Style sorted, non-overlapping UTF-8 byte ranges as in [`StyledText::with_highlights`].
    /// Selection and copying still use the original plain text.
    pub fn with_highlights(mut self, highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>) -> Self {
        self.highlights = highlights.into_iter().collect();
        self
    }

    fn render_block(self, style: TextStyleRefinement, window: &mut Window, cx: &mut App) -> SelectableBlock {
        use treen_base::input;

        let (mut element, state) = input::selectable_text_with_highlights(
            self.id,
            self.text,
            self.highlights,
            cx.theme().text_selection,
            window,
            cx,
        );
        *element.text_style() = style;
        if self.code {
            // Keep the padding outside the text's pointer and keyboard target.
            element = element.min_w_0().mx(cx.theme().space().s4);
        }
        SelectableBlock::new(element, state, self.code, window, cx)
    }
}

impl RenderOnce for SelectableText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.render_block(TextStyleRefinement::default(), window, cx)
    }
}

// Reuse the selection target's bounds for its menu and code background.
// The child must still paint when clipped so an active drag can finish.
struct SelectableBlock<R = Stateful<Div>> {
    root: R,
    outline: bool,
    semantic: bool,
    state: Entity<treen_base::input::TextSelection>,
    code: bool,
}

impl Element for SelectableBlock {
    type RequestLayoutState = <Div as Element>::RequestLayoutState;
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        // Base owns the selection and focus independently of Div's click
        // state. Only accessibility and inspection need a second ID.
        if self.semantic { Element::id(&self.root) } else { None }
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.root.source_location()
    }

    fn a11y_role(&self) -> Option<Role> {
        self.root.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.root.write_a11y_info(node);
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // The text captures its font and decorations during layout. Its
        // alignment and overflow still come from the enclosing component.
        if self.semantic || !self.root.text_style().is_some() {
            return self.root.request_layout(id, inspector, window, cx);
        }
        let text = std::mem::take(self.root.text_style());
        window.with_text_style(Some(text), |window| self.root.request_layout(id, inspector, window, cx))
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        self.root.prepaint(id, inspector, bounds, request, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request: &mut Self::RequestLayoutState,
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let bounds = hitbox.as_ref().map_or(bounds, |hitbox| hitbox.bounds);
        if self.code {
            inline::paint_background(bounds, window, cx);
        }
        if let Some(hitbox) = hitbox {
            self.keyboard_menu(hitbox, window);
        }
        // The text already handles pointer focus, selection and secondary clicks.
        if !self.semantic {
            *hitbox = None;
        }
        self.root.paint(id, inspector, bounds, request, hitbox, window, cx);
        self.focus_ring(bounds, window, cx);
    }
}

fn clipboard_menu(
    state: WeakEntity<treen_base::input::TextSelection>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    use crate::{ContextMenuItem, tr};
    use treen_base::input::ClipboardAction;

    move |menu, window, cx| {
        let focus = menu.focus_handle(cx);
        let Ok(can_copy) = state.update(cx, |s, cx| s.prepare_menu(&focus, window, cx)) else {
            return menu;
        };
        menu.item(
            ContextMenuItem::new(tr("common.copy"))
                .disabled(!can_copy)
                .action(ClipboardAction::Copy),
        )
        .item(ContextMenuItem::new(tr("common.select_all")).action(ClipboardAction::SelectAll))
    }
}

impl<R> SelectableBlock<R> {
    fn new(root: R, state: Entity<treen_base::input::TextSelection>, code: bool, window: &Window, cx: &App) -> Self {
        let block = state.read(cx);
        treen_base::input::LineTarget::on_secondary_click(block, |owner, at, window, cx| {
            crate::menu::open_pointer_menu(at, &clipboard_menu(owner.downgrade()), window, cx);
        });
        let outline =
            window.last_input_was_keyboard() && { !block.has_selection() && block.focus_handle(cx).is_focused(window) };
        Self {
            root,
            state,
            outline,
            semantic: window.is_a11y_active() || window.is_inspector_picking(cx),
            code,
        }
    }

    fn keyboard_menu(&self, hitbox: &Hitbox, window: &mut Window) {
        crate::menu::register_keyboard_menu(
            hitbox.bounds.bottom_left(),
            window,
            clipboard_menu(self.state.downgrade()),
        );
    }

    fn focus_ring(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &App) {
        if self.outline {
            let theme = cx.theme();
            let width = theme.metrics().focus_halo_width;
            let outer = bounds.dilate(theme.space().s2 + width);
            window.paint_quad(
                outline(outer, theme.ring.opacity(0.5), BorderStyle::Solid)
                    .border_widths(width)
                    .corner_radii(theme.radius().r6),
            );
        }
    }
}

/// Show one line with an ellipsis on overflow. The tooltip and accessibility
/// label always contain the full text. Use an ID unique among siblings.
pub fn truncated(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    let tip = text.into();
    let root = text_label(id, tip.clone()).min_w_0().truncate();
    treen_base::pointer_tooltip(root, move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
}

/// Show up to two lines. The tooltip and accessibility label retain the full text.
pub fn clamped(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    let tip = text.into();
    let root = text_label(id, tip.clone())
        .min_w_0()
        // Keep the default 18px leading at 14px and scale with the cell's font.
        .line_height(relative(18. / 14.))
        .whitespace_normal()
        .line_clamp(2);
    treen_base::pointer_tooltip(root, move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
}

#[cfg(test)]
mod tests {
    use super::{Typography, clamped, text_label, truncated};
    use crate::{
        ActiveTheme as _,
        tests::{accessibility_nodes, themed_app},
    };
    use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, canvas, div, px};
    use treen_theme::StatusColor;

    #[test]
    fn plain_text_matches_the_styled_block_and_keeps_its_accessible_value() {
        const WORDS: &str = "First line\n第二行 second line";
        struct Sample;
        impl Render for Sample {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let muted = cx.theme().muted_foreground;
                div()
                    .w(px(100.))
                    .child(Typography::code(WORDS).text_color(muted))
                    .child(Typography::code(WORDS).with_muted_color())
                    .child(Typography::code(WORDS.to_owned()).with_muted_color())
                    .child(Typography::code(gpui::text!(WORDS)).with_muted_color())
                    .child(
                        Typography::code(
                            canvas(
                                |_, window, cx| {
                                    let text = window.text_style();
                                    assert_eq!(text.color, cx.theme().muted_foreground);
                                    assert_eq!(text.font_family, cx.theme().font().mono);
                                    assert_eq!(text.font_weight, cx.theme().font().body().weight);
                                },
                                |_, (), window, cx| {
                                    assert_eq!(window.text_style().color, cx.theme().muted_foreground);
                                },
                            )
                            .size_1(),
                        )
                        .with_muted_color(),
                    )
                    .on_children_prepainted(|rows, _, _| {
                        for row in &rows[1..4] {
                            assert_eq!(row.size, rows[0].size);
                        }
                        assert!(rows[0].size.height > px(0.));
                    })
            }
        }
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Sample);
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            assert_eq!(nodes.values().filter(|node| node["aria"]["value"] == WORDS).count(), 1);
        });
    }

    #[test]
    fn clipped_text_keeps_its_accessible_value_and_paints_when_revealed() {
        const LABEL: &str = "Quarterly report";
        struct Panel {
            below: bool,
        }
        impl Render for Panel {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .w(px(240.))
                    .h(px(60.))
                    .overflow_hidden()
                    .underline()
                    .child(div().h(px(if self.below { 60. } else { 0. })))
                    .child(Typography::body(gpui::text!(LABEL)))
            }
        }
        let mut app = themed_app();
        let (panel, cx) = app.add_window_view(|_, _| Panel { below: true });
        cx.simulate_accessibility_activation();
        for below in [true, false, true] {
            panel.update(cx, |panel, cx| {
                panel.below = below;
                cx.notify();
            });
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                let nodes = accessibility_nodes(w);
                assert!(nodes.values().any(|node| node["aria"]["value"] == LABEL));
                assert_eq!(w.painted_underlines().is_empty(), below);
            });
        }
    }

    #[test]
    fn accessible_heading_and_informative_image_do_not_duplicate_decorative_content() {
        use crate::{Avatar, DescriptionList, Typography};
        use gpui::*;
        struct Profile;
        impl Render for Profile {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .child(Typography::heading("profile", 2, "Profile"))
                    .child(Avatar::new().name("Alex").accessible_image("photo", "Alex"))
                    .child(Avatar::new().name("Decorative"))
                    .child(DescriptionList::horizontal().item("Account", "Example", 1))
            }
        }
        let mut app = crate::tests::themed_app();
        let (_, cx) = app.add_window_view(|_, _| Profile);
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = crate::tests::accessibility_nodes(w);
            let mut aria = nodes.values().map(|node| &node["aria"]);
            assert_eq!(aria.clone().filter(|a| a["role"] == "Image").count(), 1);
            assert!(
                aria.clone()
                    .any(|a| a["role"] == "Heading" && a["level"] == 2 && a["label"] == "Profile")
            );
            assert!(aria.any(|a| a["role"] == "Label" && a["value"] == "Account"));
        });
    }

    #[test]
    fn clipped_text_preserves_the_full_accessible_value() {
        const TEXT: &str = "报告 Report 2026 / Review the latest changes and send the document to your team.";
        struct Sample;
        impl Render for Sample {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .flex_col()
                    .w(px(100.))
                    .child(text_label("single", "A"))
                    .child(truncated("one", TEXT))
                    .child(clamped("short", "A"))
                    .child(clamped("two", TEXT))
                    .child(text_label("full", TEXT))
                    .on_children_prepainted(|rows, _, _| {
                        let [single, one, short, two, full] = rows.as_slice() else {
                            panic!("expected five labels")
                        };
                        assert_eq!(one.size.height, single.size.height);
                        assert_eq!(two.size.height, short.size.height * 2.);
                        assert!(full.size.height > two.size.height);
                    })
            }
        }
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Sample);
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            assert_eq!(
                nodes
                    .values()
                    .filter(|node| node["aria"]["role"] == "Label" && node["aria"]["value"] == TEXT)
                    .count(),
                3
            );
        });
    }

    #[test]
    fn child_elements_inherit_the_variant_and_caller_overrides() {
        struct Sample;
        impl Render for Sample {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                Typography::code("cargo test")
                    .with_muted_color()
                    .text_color(cx.theme().status(StatusColor::Destructive).text)
                    .child(
                        canvas(
                            |_, _, _| (),
                            |_, (), window, cx| {
                                let style = window.text_style();
                                assert_eq!(style.color, cx.theme().status(StatusColor::Destructive).text);
                                assert_eq!(style.font_family, cx.theme().font().mono);
                                assert_eq!(style.font_weight, gpui::FontWeight::MEDIUM);
                            },
                        )
                        .size_1(),
                    )
            }
        }
        let mut app = themed_app();
        app.update(|cx| treen_theme::apply(r#"{"tokens":{"font":{"body_weight":500}}}"#, cx).unwrap());
        let (_, cx) = app.add_window_view(|_, _| Sample);
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }
}
