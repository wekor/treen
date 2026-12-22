use gpui::*;

/// The GPUI state driving a scrollbar. Uniform lists share their underlying element handle.
#[derive(Clone)]
pub enum ScrollTarget {
    /// A scrollable element or an equal-height list.
    Element(ScrollHandle),
    /// A list with measured row heights.
    List(ListState),
}

impl From<&ScrollHandle> for ScrollTarget {
    fn from(handle: &ScrollHandle) -> Self {
        Self::Element(handle.clone())
    }
}

impl From<&UniformListScrollHandle> for ScrollTarget {
    fn from(handle: &UniformListScrollHandle) -> Self {
        Self::from(&handle.0.borrow().base_handle)
    }
}

impl From<&ListState> for ScrollTarget {
    fn from(state: &ListState) -> Self {
        Self::List(state.clone())
    }
}

impl From<&super::VirtualList> for ScrollTarget {
    fn from(list: &super::VirtualList) -> Self {
        list.scroll()
    }
}

impl ScrollTarget {
    /// Visible bounds in window coordinates.
    pub fn bounds(&self) -> Bounds<Pixels> {
        match self {
            Self::Element(handle) => handle.bounds(),
            Self::List(list) => list.viewport_bounds(),
        }
    }

    /// Maximum travel, kept stable by GPUI during a drag.
    pub fn max_offset(&self) -> Point<Pixels> {
        match self {
            Self::Element(handle) => handle.max_offset(),
            Self::List(list) => list.max_offset_for_scrollbar(),
        }
    }

    /// Content translation, negative when scrolled down or to the right.
    pub fn offset(&self) -> Point<Pixels> {
        match self {
            Self::Element(handle) => handle.offset(),
            Self::List(list) => list.scroll_px_offset_for_scrollbar(),
        }
    }

    /// Move the viewport to a scrollbar position.
    pub fn set_offset(&self, offset: Point<Pixels>) {
        match self {
            Self::Element(handle) => handle.set_offset(offset),
            Self::List(list) => list.set_offset_from_scrollbar(offset),
        }
    }

    pub(super) fn set_dragging(&self, dragging: bool) {
        if let Self::List(list) = self {
            if dragging {
                list.scrollbar_drag_started();
            } else {
                list.scrollbar_drag_ended();
            }
        }
    }
}
