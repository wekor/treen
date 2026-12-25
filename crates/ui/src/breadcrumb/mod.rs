//! Ancestors navigate through the same link control as inline references.
//! The current location is always a label, even when given a callback.

use crate::icon::DirectionIcons as _;
use crate::{ActiveTheme as _, Icon, LayoutDirection, Link, Sizable as _};
use gpui::*;

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One step.
pub struct BreadcrumbItem {
    label: SharedString,
    on_click: Option<OnClick>,
    style: Option<Box<StyleRefinement>>,
}

impl BreadcrumbItem {
    /// Create a path segment with the given label.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            on_click: None,
            style: None,
        }
    }

    /// Handle navigation to this segment.
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl Styled for BreadcrumbItem {
    fn style(&mut self) -> &mut StyleRefinement {
        self.style.get_or_insert_with(Box::default)
    }
}

/// The steps to a page.
#[derive(IntoElement)]
#[must_use]
pub struct Breadcrumb {
    id: ElementId,
    items: Vec<BreadcrumbItem>,
    style: StyleRefinement,
}

impl Default for Breadcrumb {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl Breadcrumb {
    /// Create a path scoped to this call site.
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: std::panic::Location::caller().into(),
            items: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Provide a stable ID for each sibling path built in a loop or a shared helper.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Append a segment to the path.
    pub fn child(mut self, item: BreadcrumbItem) -> Self {
        self.items.push(item);
        self
    }

    /// Append segments in path order.
    pub fn children(mut self, items: impl IntoIterator<Item = BreadcrumbItem>) -> Self {
        self.items.extend(items);
        self
    }
}

impl Styled for Breadcrumb {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Breadcrumb {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let (muted, text) = (t.muted_foreground, t.foreground);
        let last = self.items.len().saturating_sub(1);
        let direction = LayoutDirection::global(cx);
        let mut nav = div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(crate::tr("common.breadcrumb"))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(t.space().s6)
            .text_sm()
            .text_color(muted);
        if direction.is_rtl() {
            nav = nav.flex_row_reverse();
        }
        nav.style().refine(&self.style);
        for (i, item) in self.items.into_iter().enumerate() {
            if i > 0 {
                nav = nav.child(Icon::new(direction.forward()).small().text_color(muted));
            }
            let id = ("crumb", i);
            let part = match item.on_click {
                Some(f) if i != last => {
                    let mut link = Link::breadcrumb(id, item.label, f);
                    if let Some(style) = item.style {
                        link.style().refine(&style);
                    }
                    link.into_any_element()
                }
                _ => {
                    let mut label = div()
                        .id(id)
                        .role(Role::Label)
                        .aria_value(item.label.clone())
                        .text_color(if i == last { text } else { muted });
                    if i == last {
                        label = label.a11y_synthetic_children(|tree| {
                            tree.parent_node().set_aria_current(accesskit::AriaCurrent::Location)
                        });
                    }
                    if let Some(style) = item.style {
                        label.style().refine(&style);
                    }
                    label.child(item.label).into_any_element()
                }
            };
            nav = nav.child(part);
        }
        nav
    }
}

#[cfg(test)]
mod tests {
    use super::{Breadcrumb, BreadcrumbItem};
    use crate::tests::{accessibility_nodes, press, themed_app};
    use gpui::{ClickEvent, Context, IntoElement, ParentElement, Render, Window, div};

    #[derive(Default)]
    struct Paths(Vec<&'static str>);

    impl Render for Paths {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let path = |nav: Breadcrumb, page: &'static str| {
                nav.child(
                    BreadcrumbItem::new("Home")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, _| this.0.push(page))),
                )
                .child(BreadcrumbItem::new(page))
            };
            div()
                .child(path(Breadcrumb::default(), "Files"))
                .child(path(Breadcrumb::default(), "Folders"))
                .children(["Images", "Projects"].map(|page| path(Breadcrumb::new().id(page), page)))
        }
    }

    #[test]
    fn sibling_paths_keep_their_navigation_nodes_and_focus_targets() {
        let mut app = themed_app();
        let (view, cx) = app.add_window_view(|_, _| Paths::default());
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let paths = nodes.values().filter(|node| node["aria"]["role"] == "Navigation");
            assert_eq!(paths.count(), 4);
        });
        for _ in 0..4 {
            cx.update(|w, cx| w.focus_next(cx));
            press(cx, "enter");
        }
        cx.update(|_, cx| assert_eq!(view.read(cx).0, ["Files", "Folders", "Images", "Projects"]));
    }
}
