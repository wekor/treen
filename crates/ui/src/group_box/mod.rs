//! A titled group of controls.

use crate::ActiveTheme as _;
use gpui::prelude::FluentBuilder as _;
use gpui::*;

use crate::Typography;

/// A titled container for related controls.
#[derive(IntoElement)]
#[must_use]
pub struct GroupBox {
    id: ElementId,
    title: Option<SharedString>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Default for GroupBox {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl GroupBox {
    /// Create a group scoped to this call site.
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: std::panic::Location::caller().into(),
            title: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Provide a stable ID when creating sibling groups in a loop or a shared builder.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Set the heading of this group.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }
}

impl ParentElement for GroupBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for GroupBox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for GroupBox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            .w_full()
            .flex()
            .flex_col()
            .gap(cx.theme().space().s12)
            .map(crate::overrides(&self.style))
            .when_some(self.title, |group, title| {
                group
                    .role(Role::Group)
                    .aria_label(title.clone())
                    .child(Typography::h4(title).multiline())
            })
            .children(self.children)
    }
}

#[cfg(test)]
mod tests {
    use super::GroupBox;
    use crate::{
        Checkbox,
        tests::{accessibility_nodes, themed_app},
    };
    use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};

    #[test]
    fn a_long_title_wraps_without_widening_the_nested_group() {
        struct Narrow;

        impl Render for Narrow {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                GroupBox::new().w(px(120.)).child(
                    div()
                        .flex()
                        .flex_col()
                        .child(GroupBox::new().title("Files"))
                        .child(GroupBox::new().title("Choose which files appear in the project sidebar"))
                        .on_children_prepainted(|bounds, _, _| {
                            let [short, long] = bounds.as_slice() else {
                                panic!("expected two groups")
                            };
                            assert_eq!(short.size.width, px(120.));
                            assert_eq!(long.size.width, short.size.width);
                            assert!(long.size.height > short.size.height);
                        }),
                )
            }
        }

        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Narrow);
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }

    struct Settings;

    impl Render for Settings {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(
                    GroupBox::default()
                        .title("Files")
                        .child(Checkbox::new("show").label("Hidden files")),
                )
                .child(
                    GroupBox::default()
                        .title("Folders")
                        .child(Checkbox::new("show").label("Empty folders")),
                )
                .children(["Photos", "Movies"].map(|title| {
                    GroupBox::new()
                        .id(title)
                        .title(title)
                        .child(Checkbox::new("show").label("Thumbnails"))
                }))
        }
    }

    #[test]
    fn sibling_groups_scope_repeated_control_ids_and_announce_their_titles() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Settings);
        cx.update(|w, cx| w.draw(cx).clear(cx));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            for (title, name) in [
                ("Files", "Hidden files"),
                ("Folders", "Empty folders"),
                ("Photos", "Thumbnails"),
                ("Movies", "Thumbnails"),
            ] {
                let group = nodes
                    .values()
                    .find(|node| node["aria"]["role"] == "Group" && node["aria"]["label"] == title)
                    .unwrap_or_else(|| panic!("missing group {title}"));
                assert!(group["children"].as_array().unwrap().iter().any(|id| {
                    let child = &nodes[id.as_str().unwrap()]["aria"];
                    child["role"] == "CheckBox" && child["label"] == name
                }));
            }
        });
    }
}
