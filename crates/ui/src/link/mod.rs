//! Navigable text and breadcrumb ancestors share the same focus and activation semantics.

use crate::ActiveTheme as _;
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::Pressable;
use unicode_segmentation::UnicodeSegmentation as _;

enum Appearance {
    Inline,
    Breadcrumb,
}

/// A navigational link. Use a link-styled button for commands.
///
/// Use [`Self::href`] for a URL or [`Self::on_click`] for in-app navigation.
/// For an icon-only link, use [`Self::accessibility_label`] to name the destination.
///
/// ```no_run
/// # use treen_ui as treen;
/// use treen::Link;
///
/// let docs = Link::new("gpui-docs")
///     .label("GPUI documentation")
///     .href("https://docs.rs/gpui");
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Link {
    control: Pressable,
    href: Option<SharedString>,
    preview_url: bool,
    appearance: Appearance,
    has_explicit_name: bool,
}

impl Link {
    /// Use an ID unique among siblings that stays with the destination when links reorder.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            control: Pressable::new(id).role(Role::Link).stop_click_propagation(),
            href: None,
            preview_url: false,
            appearance: Appearance::Inline,
            has_explicit_name: false,
        }
    }

    pub(super) fn breadcrumb(
        id: impl Into<ElementId>,
        label: SharedString,
        activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let mut link = Self::new(id).label(label).on_click(activate);
        link.appearance = Appearance::Breadcrumb;
        link
    }

    /// Append visible text. The last label supplies the default accessible name.
    pub fn label(mut self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        if !self.has_explicit_name {
            self.control = self.control.accessibility_label(text.clone());
        }
        self.child(text)
    }

    /// Override the accessible name regardless of when [`Self::label`] is called.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.has_explicit_name = true;
        self.control = self.control.accessibility_label(label);
        self
    }

    /// Open this URL with the system handler when the link is activated.
    /// The last URL wins. Any [`Self::on_click`] handlers run before the URL opens.
    pub fn href(mut self, url: impl Into<SharedString>) -> Self {
        self.href = Some(url.into());
        self
    }

    /// Show the destination in a tooltip on hover or keyboard focus.
    /// Only the label is shortened for long URLs. No request is made.
    pub fn preview_url(mut self, enabled: bool) -> Self {
        self.preview_url = enabled;
        self
    }

    /// Skip this link during Tab navigation and block both the URL and click handlers.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.control = self.control.disabled(disabled);
        self
    }

    /// Handle activation without also activating a clickable parent row.
    /// Multiple handlers run in registration order.
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.control = self.control.on_click(f);
        self
    }
}

impl ParentElement for Link {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.control.extend(elements);
    }
}

impl Styled for Link {
    fn style(&mut self) -> &mut StyleRefinement {
        self.control.style()
    }
}

impl RenderOnce for Link {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.control.is_disabled();
        if let Some(href) = self.href {
            if self.preview_url {
                self.control = crate::tooltip::attach(self.control, preview(&href), window, cx);
            }
            if window.is_a11y_active() {
                let url = href.clone();
                self.control = self.control.a11y_synthetic_children(move |tree| {
                    tree.parent_node().set_url(url.as_ref());
                });
            }
            if !disabled {
                self.control = self.control.on_click(move |_, _, cx| cx.open_url(&href));
            }
        }
        // Pressable focuses the link on mouse down. GPUI builds both styles eagerly,
        // so only the focused link needs a pressed style or a keyboard ring.
        let focused = !disabled && self.control.focus_handle(window, cx).is_focused(window);
        if focused && window.last_input_was_keyboard() {
            self.control = self.control.focus_visible(|s| s.shadow(crate::focus_ring(cx)));
        }
        let theme = cx.theme();
        let overrides = std::mem::take(self.control.style());
        let control = if disabled {
            self.control
                .opacity(theme.tokens().disabled_opacity)
                .cursor_not_allowed()
        } else {
            self.control.cursor_pointer()
        };
        let mut link = match self.appearance {
            Appearance::Inline => {
                let color = overrides.text.color.unwrap_or(theme.primary);
                control
                    .flex()
                    .items_center()
                    .gap(theme.space().s4)
                    .text_color(color)
                    .text_decoration_1()
                    .text_decoration_color(color.opacity(0.5))
                    .when(!disabled && overrides.text.underline.is_none(), |link| {
                        link.hover(|s| s.text_decoration_1().text_decoration_color(color))
                    })
                    .when(focused, |link| link.active(|s| s.text_color(color.opacity(0.6))))
            }
            Appearance::Breadcrumb => {
                let hover = theme.foreground;
                control
                    .text_color(theme.muted_foreground)
                    .hover(move |s| s.text_color(hover))
            }
        };
        link.style().refine(&overrides);
        RenderOnce::render(link, window, cx)
    }
}

fn preview(url: &SharedString) -> SharedString {
    const LIMIT: usize = 500;
    if url.len() > LIMIT
        && let Some((end, _)) = url.grapheme_indices(true).nth(LIMIT)
    {
        return format!("{}…", &url[..end]).into();
    }
    url.clone()
}

#[cfg(test)]
mod tests {
    use crate::{
        Breadcrumb, BreadcrumbItem, Icon, IconName, Link, Sizable,
        tests::{accessibility_nodes, press, themed_app},
    };
    use gpui::{
        ClickEvent, Context, InteractiveElement, IntoElement, Modifiers, MouseButton, ParentElement, Render,
        StatefulInteractiveElement, Styled, Window, div, point, px,
    };

    struct Variants;

    #[test]
    fn long_url_previews_end_on_a_grapheme_boundary() {
        let url = "e\u{301}".repeat(500);
        assert_eq!(super::preview(&url.clone().into()).as_ref(), url);
        assert_eq!(super::preview(&format!("{url}x").into()).as_ref(), format!("{url}…"));
    }

    impl Render for Variants {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let arrow = || Icon::new(IconName::ArrowRight).small();
            div()
                .flex()
                .items_center()
                .child(Link::new("plain").label("View details"))
                .child(arrow())
                .child(Link::new("with-icon").label("View details").child(arrow()))
                .on_children_prepainted(|bounds, _, _| {
                    let (plain, icon, combined) = (bounds[0].size, bounds[1].size, bounds[2].size);
                    assert_eq!(combined.height, plain.height.max(icon.height));
                    assert!(combined.width > plain.width + icon.width);
                })
        }
    }

    #[test]
    fn trailing_icon_extends_the_link_without_adding_a_line() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Variants);
        cx.update(|w, cx| w.draw(cx).clear(cx));
    }

    struct NamedLinks;

    impl Render for NamedLinks {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(Link::new("first").accessibility_label("Open file").label("Open"))
                .child(Link::new("second").label("Open").accessibility_label("Open folder"))
                .child(Link::new("parts").label("Chapter").label("Introduction"))
                .child(
                    Link::new("next")
                        .accessibility_label("Next")
                        .accessibility_label("Next page")
                        .child(Icon::new(IconName::ArrowRight)),
                )
        }
    }

    #[test]
    fn explicit_accessible_names_take_precedence_in_either_builder_order() {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| NamedLinks);
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let mut names: Vec<_> = nodes
                .values()
                .map(|node| &node["aria"])
                .filter(|aria| aria["role"] == "Link")
                .map(|aria| aria["label"].as_str().unwrap())
                .collect();
            names.sort_unstable();
            assert_eq!(names, ["Introduction", "Next page", "Open file", "Open folder"]);
        });
    }

    struct Destinations {
        links: [(&'static str, &'static str); 2],
        opened: Vec<&'static str>,
    }

    impl Render for Destinations {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().children(self.links.map(|(id, label)| {
                Link::new(id)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, _| this.opened.push(id)))
            }))
        }
    }

    #[test]
    fn keyboard_focus_follows_the_destination_across_renaming_and_reordering() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Destinations {
            links: [("file", "Open"), ("folder", "Open")],
            opened: Vec::new(),
        });
        cx.update(|w, cx| w.focus_next(cx));
        press(cx, "enter");
        view.update(cx, |view, cx| {
            view.links = [("folder", "Open"), ("file", "Reopen")];
            cx.notify();
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        press(cx, "enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).opened, ["file", "file"]));
    }

    #[test]
    fn href_alone_exposes_a_named_link_and_opens_the_last_url_on_enter() {
        struct Docs;
        impl Render for Docs {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                Link::new("docs")
                    .href("https://example.invalid/old")
                    .label("Documentation")
                    .href(String::from("https://docs.rs/gpui"))
            }
        }

        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Docs);
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let link = nodes
                .values()
                .map(|n| &n["aria"])
                .find(|n| n["role"] == "Link")
                .unwrap();
            assert_eq!(link["label"], "Documentation");
            assert!(link["on_action"].as_array().unwrap().iter().any(|a| a == "Click"));
            w.focus_next(cx);
        });
        assert!(cx.opened_url().is_none());
        press(cx, "enter");
        assert_eq!(cx.opened_url().as_deref(), Some("https://docs.rs/gpui"));
    }

    #[test]
    fn disabled_link_blocks_activation_and_parent_clicks_and_skips_tab() {
        struct Row;
        impl Render for Row {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .id("row")
                    .on_click(|_, _, _| panic!("parent clicked"))
                    .child(
                        Link::new("locked")
                            .label("Locked")
                            .disabled(true)
                            .href("https://example.invalid/locked")
                            .on_click(|_, _, _| panic!("disabled link clicked"))
                            .size(px(60.)),
                    )
                    .child(Link::new("next").label("Next").href("https://example.invalid/next"))
            }
        }

        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Row);
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let link = nodes
                .values()
                .map(|n| &n["aria"])
                .find(|a| a["label"] == "Locked")
                .unwrap();
            assert_eq!(link["role"], "Link");
            assert!(
                !link["on_action"]
                    .as_array()
                    .is_some_and(|actions| actions.iter().any(|a| a == "Click"))
            );
        });
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        assert!(cx.opened_url().is_none());
        cx.update(|w, cx| w.focus_next(cx));
        press(cx, "enter");
        assert_eq!(cx.opened_url().as_deref(), Some("https://example.invalid/next"));
    }

    #[test]
    fn hover_preserves_the_underline_and_press_temporarily_dims_the_text() {
        use gpui::{Hsla, VisualTestContext, canvas, red};
        use std::{cell::Cell, rc::Rc};

        struct Sample(Rc<Cell<Hsla>>);
        impl Render for Sample {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let ink = self.0.clone();
                div().child(
                    Link::new("details")
                        .label("Details")
                        .text_color(red())
                        .size(px(80.))
                        .child(canvas(|_, _, _| (), move |_, (), w, _| ink.set(w.text_style().color)).size_1())
                        .on_click(|_, _, _| {}),
                )
            }
        }

        let mut app = themed_app();
        let ink = Rc::new(Cell::new(Hsla::default()));
        let (_, cx) = app.add_window_view(|_, _| Sample(ink.clone()));
        let colors = |cx: &mut VisualTestContext| {
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                let lines = w.painted_underlines();
                assert_eq!(lines[0].thickness.as_f32(), w.scale_factor());
                (ink.get(), lines[0].color)
            })
        };
        let inside = point(px(10.), px(10.));
        cx.simulate_mouse_move(point(px(100.), px(10.)), None, Modifiers::default());
        assert_eq!(colors(cx), (red(), red().opacity(0.5)));
        cx.simulate_mouse_move(inside, None, Modifiers::default());
        assert_eq!(colors(cx), (red(), red()));
        cx.simulate_mouse_down(inside, MouseButton::Left, Modifiers::default());
        assert_eq!(colors(cx), (red().opacity(0.6), red()));
        cx.simulate_mouse_up(inside, MouseButton::Left, Modifiers::default());
        assert_eq!(colors(cx), (red(), red()));
    }

    #[derive(Default)]
    struct Navigation(Vec<&'static str>);

    impl Render for Navigation {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let activate = |name| cx.listener(move |this, _: &ClickEvent, _, _| this.0.push(name));
            div()
                .id("row")
                .on_click(activate("row"))
                .child(
                    Link::new("details")
                        .label("Details")
                        .size(px(60.))
                        .href("https://example.invalid/details")
                        .on_click(activate("details")),
                )
                .child(
                    Breadcrumb::new()
                        .child(BreadcrumbItem::new("Parent").on_click(activate("parent")))
                        .child(BreadcrumbItem::new("Current").on_click(activate("current"))),
                )
                .child(div().id("after").tab_index(0).size(px(20.)).on_click(activate("after")))
        }
    }

    #[test]
    fn navigation_activates_once_and_skips_the_current_location() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Navigation::default());
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let roles = || nodes.values().map(|node| &node["aria"]);
            assert_eq!(roles().filter(|a| a["role"] == "Link").count(), 2);
            for name in ["Details", "Parent"] {
                let link = roles().find(|a| a["role"] == "Link" && a["label"] == name).unwrap();
                assert!(link["on_action"].as_array().unwrap().iter().any(|a| a == "Click"));
            }
            assert!(roles().any(|a| a["role"] == "Navigation"));
            assert!(roles().any(|a| a["role"] == "Label" && a["value"] == "Current"));
        });
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
        assert_eq!(cx.opened_url().as_deref(), Some("https://example.invalid/details"));
        press(cx, "enter");
        for _ in 0..2 {
            cx.update(|w, cx| w.focus_next(cx));
            press(cx, "enter");
        }
        cx.update(|_, cx| assert_eq!(view.read(cx).0, ["details", "details", "parent", "after"]));
    }

    #[test]
    fn releasing_outside_the_link_does_not_activate_the_parent_row() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Navigation::default());
        let inside = point(px(10.), px(10.));
        let outside = point(px(80.), px(10.));
        cx.simulate_mouse_down(inside, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(outside, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(outside, MouseButton::Left, Modifiers::default());
        assert!(cx.opened_url().is_none());
        cx.update(|_, cx| assert!(view.read(cx).0.is_empty()));

        cx.simulate_click(outside, Modifiers::default());
        cx.update(|_, cx| assert_eq!(view.read(cx).0, ["row"]));
    }
}
