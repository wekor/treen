//! Shared type scale and text helpers.

mod span;

use gpui::*;
use smallvec::{SmallVec, smallvec};

use crate::{ActiveTheme as _, Tooltip};
pub(crate) use span::{button_label, single_line_label};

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
/// Children supply their own accessibility information. Use [`text_label`] or
/// `gpui::text!` for text that should be read independently.
#[derive(IntoElement)]
#[must_use]
pub struct Typography {
    variant: Variant,
    heading: Option<(ElementId, usize, SharedString)>,
    muted: bool,
    multiline: bool,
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

    /// Display inline code in the theme's monospace family.
    pub fn code(text: impl IntoElement) -> Self {
        Self::new(Variant::Code, text)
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let scale = theme.typography();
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
            font_family: matches!(self.variant, Variant::Code).then(|| theme.font().mono.clone()),
            ..Default::default()
        };
        let mut children = self.children;
        if self.heading.is_none()
            && self.style.is_none()
            && let [child] = children.as_mut_slice()
            && span::is_text(child)
        {
            return span::plain(children.remove(0), text);
        }
        let mut root = div().children(children);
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
                            },
                        )
                        .size_1(),
                    )
            }
        }
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Sample);
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }
}
