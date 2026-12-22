//! A divider with an optional centered label.

use gpui::*;

use crate::{ActiveTheme as _, style::BORDER_WIDTH};

/// A horizontal rule. Only its optional label appears in the accessibility tree.
#[derive(IntoElement)]
#[must_use]
pub struct Separator {
    label: Option<(ElementId, SharedString)>,
}

impl Separator {
    /// Create a horizontal dividing line.
    pub fn horizontal() -> Self {
        Self { label: None }
    }

    /// Center text over the line. An empty string restores the plain rule.
    /// In a loop, give each row an ID or use [`Self::label_with_id`].
    #[track_caller]
    pub fn label(self, label: impl Into<SharedString>) -> Self {
        self.label_with_id(std::panic::Location::caller(), label)
    }

    /// Distinguish labels created at the same call site.
    pub fn label_with_id(mut self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.label = (!label.is_empty()).then(|| (id.into(), label));
        self
    }
}

impl RenderOnce for Separator {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let rule = || div().flex_1().h(BORDER_WIDTH).bg(t.border);
        let row = div()
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .min_h(BORDER_WIDTH)
            .child(rule());
        match self.label {
            None => row,
            Some((id, label)) => {
                let text = if window.is_a11y_active() {
                    Text::new(id, label)
                } else {
                    Text::new_inaccessible(label)
                };
                row.child(
                    div()
                        .px(t.space().sm)
                        .py(t.space().xs)
                        .text_size(t.typography().small.text_size())
                        .line_height(relative(t.typography().small.line_height))
                        .text_color(t.muted_foreground)
                        .child(text),
                )
                .child(rule())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Separator;
    use crate::{
        ActiveTheme as _,
        tests::{accessibility_nodes, themed_app},
    };
    use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px, size};

    struct Rules;

    impl Render for Rules {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .w(px(160.))
                .child(Separator::horizontal())
                .child(div().flex().h(px(33.)).child(Separator::horizontal()))
                .child(Separator::horizontal().label("Or"))
                .child(Separator::horizontal().label("Or").label(""))
                .child(div().flex().h(px(33.)).items_end().child(Separator::horizontal()))
                .on_children_prepainted(|rows, _, _| {
                    assert_eq!(rows[0].size, size(px(160.), px(1.)));
                    assert!(rows[2].size.height > px(1.));
                    assert_eq!(rows[3].size, rows[0].size);
                    assert_eq!(rows[4].size.height, px(33.));
                })
        }
    }

    #[test]
    fn only_nonempty_labels_are_readable_after_accessibility_activates() {
        struct Options;

        impl Render for Options {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .child(Separator::horizontal())
                    .child(Separator::horizontal().label(""))
                    .child(Separator::horizontal().label("Or"))
                    .child(Separator::horizontal().label("或"))
                    .children(["first", "second"].map(|id| Separator::horizontal().label_with_id(id, "Next")))
            }
        }

        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Options);
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let mut labels = nodes
                .values()
                .filter(|n| n["aria"]["role"] == "Label")
                .map(|n| n["aria"]["value"].as_str().unwrap())
                .collect::<Vec<_>>();
            labels.sort_unstable();
            assert_eq!(labels, ["Next", "Next", "Or", "或"]);
        });
    }

    #[test]
    fn horizontal_rules_stay_one_pixel_high_and_center_in_stretched_rows() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Rules);
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let quads = w.painted_quads();
            let mut lines = quads
                .iter()
                .filter(|q| q.background.as_solid() == Some(cx.theme().border));
            for y in [0., 17.] {
                let line = lines.next().unwrap().bounds;
                assert_eq!(line.origin.y.as_f32() / w.scale_factor(), y);
                assert_eq!(line.size.width.as_f32() / w.scale_factor(), 160.);
                assert_eq!(line.size.height.as_f32() / w.scale_factor(), 1.);
            }
            let left = lines.next().unwrap().bounds;
            let right = lines.next().unwrap().bounds;
            assert_eq!(left.top(), right.top());
            assert!(left.right() < right.left());
            assert!((left.size.width - right.size.width).as_f32().abs() <= w.scale_factor());
            assert!(
                !quads
                    .iter()
                    .any(|q| q.background.as_solid() == Some(cx.theme().background))
            );
            let empty = lines.next().unwrap().bounds;
            let bottom = lines.next().unwrap().bounds;
            assert_eq!((bottom.origin.y - empty.bottom()).as_f32() / w.scale_factor(), 32.);
        });
    }
}
