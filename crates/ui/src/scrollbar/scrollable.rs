//! Apply Treen's shared scrollbar to an existing GPUI viewport or give a div its own viewport.

use std::panic::Location;

use gpui::*;
use treen_base::{ScrollTarget, scroll_bounce};

use super::Scrollbar;

/// Scrollbar overlays are siblings of the tracked content so that their tracks stay fixed.
pub trait ScrollableElement: InteractiveElement + Styled + ParentElement + Element + Sized {
    /// A vertical bar over an existing GPUI viewport, including uniform and measured lists.
    #[track_caller]
    fn vertical_scrollbar(self, handle: impl Into<ScrollTarget>) -> Self {
        self.child(Scrollbar::vertical(handle))
    }

    /// A horizontal bar over an existing GPUI viewport.
    #[track_caller]
    fn horizontal_scrollbar(self, handle: &ScrollHandle) -> Self {
        self.child(Scrollbar::horizontal(handle))
    }

    /// Two independent axes over one viewport with equal spacing at the corner.
    #[track_caller]
    fn scrollbars(self, handle: &ScrollHandle) -> Self {
        self.child(Scrollbar::both(handle))
    }

    /// The element scrolls up and down, a bar over it; it keeps its own size, its children scroll in it.
    #[track_caller]
    fn overflow_y_scrollbar(mut self) -> Scrollable<Self> {
        let id = self
            .interactivity()
            .element_id
            .clone()
            .unwrap_or_else(|| ElementId::CodeLocation(*Location::caller()));
        Scrollable {
            id: (id, "scroll").into(),
            element: self,
        }
    }
}

impl ScrollableElement for Div {}
impl<E> ScrollableElement for Stateful<E>
where
    E: ParentElement + Styled + Element,
    Self: InteractiveElement,
{
}

/// An element made a scroll area (`overflow_y_scrollbar`).
#[derive(IntoElement)]
#[must_use]
pub struct Scrollable<E: InteractiveElement + Styled + ParentElement + Element> {
    id: ElementId,
    element: E,
}

impl<E: InteractiveElement + Styled + ParentElement + Element> Scrollable<E> {
    /// Its key, where one place makes several (they would share one place scrolled to otherwise).
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }
}

impl<E: InteractiveElement + Styled + ParentElement + Element> Styled for Scrollable<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl<E: InteractiveElement + Styled + ParentElement + Element> ParentElement for Scrollable<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.element.extend(elements)
    }
}

impl<E: InteractiveElement + Styled + ParentElement + Element> InteractiveElement for Scrollable<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.element.interactivity()
    }
}

impl<E: InteractiveElement + Styled + ParentElement + Element + 'static> RenderOnce for Scrollable<E> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let handle = window
            .use_keyed_state(self.id.clone(), cx, |_, _| ScrollHandle::default())
            .read(cx)
            .clone();
        // The viewport takes the flex allocation. Its content can grow without displacing siblings.
        let style = self.element.style();
        let outer = StyleRefinement {
            size: style.size.clone(),
            min_size: style.min_size.clone(),
            max_size: style.max_size.clone(),
            flex_grow: style.flex_grow,
            flex_shrink: style.flex_shrink,
            flex_basis: style.flex_basis,
            align_self: style.align_self,
            overflow: PointRefinement {
                x: None,
                y: Some(Overflow::Hidden),
            },
            ..Default::default()
        };
        let mut content = self
            .element
            .id((self.id.clone(), "content"))
            .flex_none()
            .h_auto()
            .min_h_full();
        content.style().max_size.height = None;
        let area = div()
            .id((self.id.clone(), "area"))
            .size_full()
            .flex()
            .flex_col()
            .track_scroll(&handle)
            .overflow_y_scroll()
            // Leave horizontal gestures to the enclosing view.
            .restrict_scroll_to_axis()
            .child(content);
        let mut host = div().id(self.id).size_full();
        host.style().refine(&outer);
        host.relative()
            .flex()
            .flex_col()
            .child(scroll_bounce("bounce", &handle, area))
            .vertical_scrollbar(&handle)
    }
}

#[cfg(test)]
mod tests {
    use super::ScrollableElement;
    use gpui::{InteractiveElement, div};

    #[test]
    fn sibling_scroll_areas_at_the_same_call_site_have_separate_handles() {
        let area = |i: usize| div().id(("area", i)).overflow_y_scrollbar().id;
        assert_ne!(area(0), area(1));
        assert_eq!(area(1), area(1));
    }
}
