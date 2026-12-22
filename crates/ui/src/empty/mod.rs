//! An empty state with a title, optional icon, description and actions.

use crate::style::LABEL_MARK_SIZE;
use crate::{ActiveTheme as _, Icon};
use gpui::prelude::FluentBuilder as _;
use gpui::*;

const MAX_WIDTH: Pixels = px(384.);
const TILE: Pixels = px(32.);

/// Explain an empty view and offer optional actions. Children stack vertically.
/// Wrap related buttons in a row to show them side by side.
#[derive(IntoElement)]
#[must_use]
pub struct Empty {
    id: ElementId,
    icon: Option<Icon>,
    title: SharedString,
    description: Option<SharedString>,
    actions: Vec<AnyElement>,
}

impl Empty {
    /// Create an empty state scoped to this call site.
    #[track_caller]
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            id: std::panic::Location::caller().into(),
            icon: None,
            title: title.into(),
            description: None,
            actions: Vec::new(),
        }
    }

    /// Provide a stable ID for sibling empty states built in a loop or a shared helper.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Place an icon above the title.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Show supporting text below the empty state title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
}

impl ParentElement for Empty {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.actions.extend(elements);
    }
}

impl RenderOnce for Empty {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let label = |name: &'static str, value: SharedString| {
            if window.is_a11y_active() {
                Text::new((self.id.clone(), name).into(), value)
            } else {
                Text::new_inaccessible(value)
            }
        };
        let header = div()
            .w_full()
            .max_w(MAX_WIDTH)
            .flex()
            .flex_col()
            .items_center()
            .gap(theme.space().sm)
            .text_size(theme.font().body_size())
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.foreground)
            .when_some(self.icon, |header, icon| {
                header.child(
                    div()
                        .size(TILE)
                        .mb(theme.space().sm)
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme.radius().lg)
                        .bg(theme.muted)
                        .text_size(LABEL_MARK_SIZE)
                        .child(icon),
                )
            })
            .child(label("title", self.title))
            .when_some(self.description, |header, text| {
                header.child(
                    div()
                        .w_full()
                        .font_weight(window.text_style().font_weight)
                        .line_height(relative(theme.font().body().line_height))
                        .text_color(theme.muted_foreground)
                        .child(label("description", text)),
                )
            });

        div()
            .w_full()
            .min_w_0()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(theme.space().lg)
            .p(theme.space().xl)
            .text_center()
            .child(header)
            .when(!self.actions.is_empty(), |empty| {
                empty.child(
                    div()
                        .id(self.id)
                        .w_full()
                        .max_w(MAX_WIDTH)
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(theme.space().md)
                        .text_size(theme.font().body_size())
                        .children(self.actions),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::Empty;
    use crate::{
        Button, IconName,
        tests::{accessibility_nodes, press, themed_app},
    };
    use gpui::{ClickEvent, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};

    #[test]
    fn narrow_descriptions_wrap_without_merging_sibling_actions() {
        struct Panels;
        impl Render for Panels {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let panel = |id: &'static str, detail: &'static str| {
                    div().w(px(180.)).child(
                        Empty::new("No files")
                            .id(id)
                            .icon(IconName::Folder)
                            .description(detail)
                            .child(Button::new("add").label("Add")),
                    )
                };
                div()
                    .flex()
                    .items_start()
                    .child(panel("short", "Try again"))
                    .child(panel(
                        "long",
                        "添加文件后将在此显示。 Choose a file from a different folder to continue.",
                    ))
                    .on_children_prepainted(|panels, _, _| {
                        let [short, long] = panels.as_slice() else {
                            panic!("expected two panels")
                        };
                        assert_eq!(short.size.width, px(180.));
                        assert_eq!(short.size.width, long.size.width);
                        assert!(long.size.height > short.size.height);
                    })
            }
        }
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Panels);
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            assert_eq!(
                nodes
                    .values()
                    .filter(|n| n["aria"]["role"] == "Button" && n["aria"]["label"] == "Add")
                    .count(),
                2
            );
        });
    }

    #[derive(Default)]
    struct Results(usize);

    impl Render for Results {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(
                    Empty::new("No files").description("Choose a folder").child(
                        Button::new("title")
                            .label("Open")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.0 += 1)),
                    ),
                )
                .child(Empty::new("No folders"))
                .children(["No photos", "No videos"].map(|title| Empty::new(title).id(title)))
        }
    }

    #[test]
    fn titles_and_optional_details_are_readable_alongside_actions() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Results::default());
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.focus_next(cx);
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            for text in ["No files", "Choose a folder", "No folders", "No photos", "No videos"] {
                assert_eq!(
                    nodes
                        .values()
                        .filter(|n| n["aria"]["role"] == "Label" && n["aria"]["value"] == text)
                        .count(),
                    1,
                    "{text}"
                );
            }
            assert!(
                nodes
                    .values()
                    .any(|n| n["aria"]["role"] == "Button" && n["aria"]["label"] == "Open")
            );
        });
        press(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).0, 1));
    }
}
