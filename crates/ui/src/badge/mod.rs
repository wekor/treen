//! Single-line, non-interactive status badges. A label can be paired with a decorative prefix.

use gpui::*;
use smallvec::SmallVec;
use treen_theme::StatusColor;

use crate::style::{BORDER_WIDTH, badge_height};
use crate::{ActiveTheme as _, ColorName};

#[derive(Clone, Copy)]
enum Variant {
    Primary,
    Secondary,
    Status(StatusColor),
    Ghost,
    Color(ColorName),
    Custom { bg: Hsla, fg: Hsla, border: Hsla },
}

/// A non-interactive status label with optional inline content.
#[derive(IntoElement)]
#[must_use]
pub struct Badge {
    variant: Variant,
    outline: bool,
    has_prefix: bool,
    children: SmallVec<[AnyElement; 1]>,
    label_count: usize,
    style: Option<Box<StyleRefinement>>,
}

impl Badge {
    fn of(variant: Variant) -> Self {
        Self {
            variant,
            outline: false,
            has_prefix: false,
            children: SmallVec::new(),
            label_count: 0,
            style: None,
        }
    }

    /// Filled with the theme's primary color.
    pub fn primary() -> Self {
        Self::of(Variant::Primary)
    }

    /// The muted gray behind the words.
    pub fn secondary() -> Self {
        Self::of(Variant::Secondary)
    }

    /// Informational status using the active theme.
    pub fn info() -> Self {
        Self::of(Variant::Status(StatusColor::Info))
    }

    /// Successful or completed status.
    pub fn success() -> Self {
        Self::of(Variant::Status(StatusColor::Success))
    }

    /// A status that needs attention.
    pub fn warning() -> Self {
        Self::of(Variant::Status(StatusColor::Warning))
    }

    /// Error or destructive status.
    pub fn destructive() -> Self {
        Self::of(Variant::Status(StatusColor::Destructive))
    }

    /// Show the label without a background or border.
    pub fn ghost() -> Self {
        Self::of(Variant::Ghost)
    }

    /// The active appearance determines which shades of the hue to use.
    pub fn color(color: ColorName) -> Self {
        Self::of(Variant::Color(color))
    }

    /// Set the background, foreground and border explicitly.
    pub fn custom(bg: Hsla, fg: Hsla, border: Hsla) -> Self {
        Self::of(Variant::Custom { bg, fg, border })
    }

    /// Reserve the smaller leading inset for a mark before the label.
    pub fn prefix(mut self, mark: impl IntoElement) -> Self {
        self.children
            .insert(0, div().flex_none().child(mark).into_any_element());
        self.has_prefix = true;
        self
    }

    /// Expose the text separately from any decorative icon. In a list, give each row a stable ID.
    #[track_caller]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let mut id = ElementId::from(std::panic::Location::caller());
        // A loop can add several labels at the same call site. Decorative children don't count.
        if self.label_count > 0 {
            id = (id, self.label_count.to_string()).into();
        }
        self.label_count += 1;
        self.child(crate::typography::single_line_label(Text::new(id, label.into())))
    }

    /// Remove the fill and retain the status or custom foreground.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }
}

impl ParentElement for Badge {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Badge {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }
}

impl RenderOnce for Badge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let height = badge_height(window, t);
        let none = gpui::transparent_black();
        let (bg, fg, border) = match (self.outline, self.variant) {
            (_, Variant::Status(role)) => {
                let colors = t.status(role);
                if self.outline {
                    (none, colors.text, colors.fill.opacity(0.4))
                } else {
                    (colors.soft, colors.text, none)
                }
            }
            (false, Variant::Primary) => (t.primary, t.primary_foreground, none),
            (false, Variant::Secondary) => (t.secondary, t.secondary_foreground, none),
            (false, Variant::Ghost) => (none, t.foreground, none),
            (false, Variant::Color(c)) => (t.tint_background(c), t.badge_foreground(c), none),
            (false, Variant::Custom { bg, fg, border }) => (bg, fg, border),
            (true, Variant::Color(c)) => (none, t.badge_foreground(c), t.tint_border(c)),
            // An outlined custom badge retains its own text and border colors.
            (true, Variant::Custom { fg, border, .. }) => (none, fg, border),
            (true, _) => (none, t.foreground, t.border),
        };
        let mut root = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(height)
            .gap(t.space().s4)
            .pl(if self.has_prefix { t.space().s6 } else { t.space().s8 })
            .pr(t.space().s8)
            .rounded_full()
            .border(BORDER_WIDTH)
            .border_color(border)
            .bg(bg)
            .text_color(fg)
            .text_size(t.typography().small.text_size())
            .line_height(height - BORDER_WIDTH * 2.)
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .overflow_hidden();
        if let Some(style) = self.style {
            root.style().refine(&style);
        }
        root.children(self.children)
    }
}

#[cfg(test)]
mod tests {
    use super::Badge;
    use crate::{ActiveTheme as _, tests::themed_app};
    use gpui::{
        Context, InteractiveElement, IntoElement, ParentElement, Render, Role, StatefulInteractiveElement, Styled,
        Window, div, px, size,
    };
    use treen_theme::StatusColor;

    const LONG_LABEL: &str = "等待下一阶段的审核与确认";

    struct Badges;

    impl Render for Badges {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mark = || div().size(px(8.));
            div()
                .flex()
                .items_start()
                .child(Badge::primary().label("Ready"))
                .child(Badge::primary().child(crate::text_label("reference", "Ready")))
                .child(Badge::success().label("Synced").prefix(mark()).outline())
                .child(
                    Badge::success()
                        .prefix(mark())
                        .child(crate::text_label("expected", "Synced")),
                )
                .child(Badge::secondary().child(mark()).label("Count").child(mark()).w(px(96.)))
                .children(
                    (0..2usize).map(|row| div().id(("row", row)).child(Badge::info().w(px(48.)).label(LONG_LABEL))),
                )
                .on_children_prepainted(|bounds, _, _| {
                    assert_eq!(bounds[0].size, bounds[1].size);
                    assert_eq!(bounds[2].size, bounds[3].size);
                    assert_eq!(bounds[4].size, size(px(96.), crate::style::BADGE_HEIGHT));
                    for row in &bounds[5..] {
                        assert_eq!(row.size, size(px(48.), crate::style::BADGE_HEIGHT));
                    }
                })
        }
    }

    #[test]
    fn labels_keep_their_size_and_appear_when_accessibility_starts_late() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Badges);
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = crate::tests::accessibility_nodes(w);
            for (text, count) in [("Ready", 2), ("Synced", 2), ("Count", 1), (LONG_LABEL, 2)] {
                let labels = nodes.values().map(|n| &n["aria"]);
                assert_eq!(
                    labels.filter(|a| a["role"] == "Label" && a["value"] == text).count(),
                    count
                );
            }
        });
    }

    #[test]
    fn a_narrow_parent_clips_the_label_to_one_line_and_keeps_its_full_value() {
        struct Narrow;
        impl Render for Narrow {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .flex()
                    .flex_col()
                    .w(px(60.))
                    .underline()
                    .child(Badge::secondary().line_height(px(14.)).label(LONG_LABEL))
            }
        }

        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Narrow);
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let lines = w.painted_underlines();
            assert_eq!(lines.len(), 1);
            let clip = lines[0].content_mask.bounds;
            let inset = cx.theme().space().s8 + crate::style::BORDER_WIDTH;
            assert_eq!(clip.size, size(px(60.) - inset * 2., px(14.)).scale(w.scale_factor()));
            let nodes = crate::tests::accessibility_nodes(w);
            assert!(nodes.values().any(|node| node["aria"]["value"] == LONG_LABEL));
        });
    }

    #[test]
    fn outlines_keep_status_and_custom_colors_without_the_fill() {
        struct Outlines;

        impl Render for Outlines {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let t = cx.theme();
                let check_color = |expected| {
                    gpui::canvas(
                        |_, _, _| (),
                        move |_, (), window, _| assert_eq!(window.text_style().color, expected),
                    )
                    .size_1()
                };
                div()
                    .child(
                        Badge::destructive()
                            .outline()
                            .label("Failed")
                            .child(check_color(t.status(StatusColor::Destructive).text)),
                    )
                    .child(
                        Badge::custom(t.primary.opacity(0.1), t.primary, t.primary)
                            .outline()
                            .label("Custom")
                            .child(check_color(t.primary)),
                    )
            }
        }

        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Outlines);
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let quads = w.painted_quads();
            let t = cx.theme();
            for (border, fill) in [
                (t.destructive.opacity(0.4), t.status(StatusColor::Destructive).soft),
                (t.primary, t.primary.opacity(0.1)),
            ] {
                assert!(quads.iter().any(|q| q.border_color == border));
                assert!(!quads.iter().any(|q| q.background.as_solid() == Some(fill)));
            }
        });
    }

    struct Mixed(&'static str);

    impl Render for Mixed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let badge = ["Stage", self.0]
                .into_iter()
                .fold(Badge::secondary(), |b, text| b.label(text));
            div()
                .id("group")
                .role(Role::Group)
                .child(badge.child(gpui::text!("End")).prefix(gpui::text!("Start")))
        }
    }

    #[test]
    fn repeated_labels_keep_distinct_ids_and_order_when_the_value_changes() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Mixed("Ready"));
        cx.simulate_accessibility_activation();
        let mut previous = None;
        for value in ["Ready", "Done"] {
            cx.update(|window, cx| {
                view.update(cx, |view, cx| {
                    view.0 = value;
                    cx.notify();
                });
                window.draw(cx).clear(cx);
                let nodes = crate::tests::accessibility_nodes(window);
                let group = nodes.values().find(|n| n["aria"]["role"] == "Group").unwrap();
                let children: Vec<_> = group["children"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|id| &nodes[id.as_str().unwrap()])
                    .collect();
                let labels: Vec<_> = children.iter().map(|n| n["aria"]["value"].as_str().unwrap()).collect();
                assert_eq!(labels, ["Start", "Stage", value, "End"]);
                let id = children[2]["accesskit_id"].as_str().unwrap();
                assert_ne!(children[1]["accesskit_id"], id);
                if let Some(old) = previous.replace(id.to_owned()) {
                    assert_eq!(old, id);
                }
            });
        }
    }
}
