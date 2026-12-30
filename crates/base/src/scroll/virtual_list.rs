//! One persistent handle for GPUI's uniform and measured virtual lists.

use super::ScrollTarget;
use gpui::*;
use std::{cell::Cell, rc::Rc};

/// A snapshot of the current ordering of position-keyed items. GPUI retains
/// pending presses by element ID even when a new callback replaces the old one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListRevision(u64);

impl ListRevision {
    /// Invalidate callbacks and pending presses when items are replaced or filtered.
    pub fn advance(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }

    /// Give a positional item a fresh ID after a change. Keep the list, its header
    /// and any items with stable keys independent of this revision.
    pub fn item_id(self, index: usize) -> ElementId {
        // GPUI's inline ID holds both numbers without hashing or formatting per row.
        let mut id = [0; 20];
        id[..8].copy_from_slice(&self.0.to_ne_bytes());
        id[8..16].copy_from_slice(&(index as u64).to_ne_bytes());
        ElementId::OpaqueId(id)
    }
}

/// Keep one handle per viewport. Clones address the same scroll position.
/// GPUI computes the visible rows, measures their content and handles wheel input.
#[derive(Clone)]
pub struct VirtualList(Rc<Viewport>);

struct Viewport {
    layout: Layout,
    pending: Cell<Option<ScrollRequest>>,
    // GPUI updates the offset before the wheel event bubbles out of the list.
    last_y: Cell<Pixels>,
}

#[derive(Clone, Copy)]
enum ScrollRequest {
    Item(usize, ScrollStrategy),
    End,
}

impl ScrollRequest {
    fn resolve(self, count: usize) -> Option<(usize, ScrollStrategy)> {
        match self {
            Self::Item(index, strategy) => (index < count).then_some((index, strategy)),
            Self::End => Some((count.checked_sub(1)?, ScrollStrategy::Bottom)),
        }
    }
}

enum Layout {
    Uniform(UniformListScrollHandle),
    Measured(Measured),
}

struct Measured {
    state: ListState,
    estimate: Cell<Pixels>,
    // A render pass can be discarded before prepaint. Only count rows with real heights or hints.
    hinted: Cell<usize>,
    swipe: Cell<OngoingScroll>,
    corrected: Cell<bool>,
}

impl Default for VirtualList {
    fn default() -> Self {
        Self::uniform()
    }
}

impl VirtualList {
    fn new(layout: Layout) -> Self {
        Self(Rc::new(Viewport {
            layout,
            pending: Cell::default(),
            last_y: Cell::default(),
        }))
    }

    /// Every row has the same explicit height. GPUI measures a sample row for the pitch.
    pub fn uniform() -> Self {
        Self::new(Layout::Uniform(UniformListScrollHandle::new()))
    }

    /// Rows can have different heights. GPUI replaces the estimate as it measures each row.
    /// Batch incoming rows before rendering. GPUI 0.3 restores estimates for offscreen
    /// additions by visiting the entire list. Use [Self::uniform] for fixed-height rows.
    pub fn measured(estimate: Pixels) -> Self {
        Self::with_state(ListState::new(0, ListAlignment::Top, Pixels::ZERO), estimate)
    }

    // Focusable lists register their handles on the GPUI state before layout.
    pub(crate) fn with_state(state: ListState, estimate: Pixels) -> Self {
        Self::new(Layout::Measured(Measured {
            state,
            estimate: Cell::new(estimate),
            hinted: Cell::default(),
            swipe: Cell::default(),
            corrected: Cell::default(),
        }))
    }

    /// Replace the measured list's height estimate after a change in row density.
    /// Preserve the top row and its offset. Uniform lists measure their own row height.
    pub fn set_estimated_height(&self, height: Pixels) {
        if let Layout::Measured(rows) = &self.0.layout
            && rows.estimate.replace(height) != height
        {
            let state = &rows.state;
            let anchor = state.logical_scroll_top();
            state.reset_with_uniform_height(state.item_count(), height);
            state.scroll_to(anchor);
        }
    }

    /// Attach the same scrollbar to either layout.
    pub fn scroll(&self) -> ScrollTarget {
        match &self.0.layout {
            Layout::Uniform(handle) => handle.into(),
            Layout::Measured(rows) => (&rows.state).into(),
        }
    }

    /// Bring a zero-based row into view with minimal movement.
    pub fn reveal(&self, index: usize) {
        self.scroll_to_item(index, ScrollStrategy::Nearest);
    }

    /// Align a zero-based row on the next layout, clamping at the list edges.
    /// Top, center and bottom also reposition an already visible row. Nearest
    /// keeps it in view. The last request wins and invalid indices are ignored.
    pub fn scroll_to_item(&self, index: usize, strategy: ScrollStrategy) {
        self.0.pending.set(Some(ScrollRequest::Item(index, strategy)));
    }

    /// Return to the beginning, including when the first row is already partly visible.
    pub fn scroll_to_top(&self) {
        self.scroll_to_item(0, ScrollStrategy::Top);
    }

    /// Scroll to the end once, including any rows appended before the next layout.
    pub fn scroll_to_bottom(&self) {
        self.0.pending.set(Some(ScrollRequest::End));
    }

    /// Fill a bounded viewport. Give interactive rows stable IDs. The renderer must also
    /// be safe to call for layout measurements, independently of visible rows.
    pub fn render<E: IntoElement>(
        &self,
        id: impl Into<ElementId>,
        count: usize,
        row: impl Fn(usize, &mut Window, &mut App) -> E + 'static,
    ) -> Stateful<Div> {
        let scroll = self.scroll();
        let previous_width = scroll.bounds().size.width;
        // A parent may measure an element or discard it without displaying it. Commit
        // requests and changes to the shared row count only when we have a viewport.
        let viewport = self.0.clone();
        let content = container_query(move |size, window, cx| {
            let target = viewport.pending.take().and_then(|request| request.resolve(count));
            match &viewport.layout {
                Layout::Uniform(handle) => {
                    if let Some((index, strategy)) = target {
                        handle.scroll_to_item_strict(index, strategy);
                    }
                    let mut rows = uniform_list("rows", count, move |range, window, cx| {
                        range.map(|i| row(i, window, cx)).collect()
                    })
                    .track_scroll(handle)
                    .size_full();
                    rows.style().restrict_scroll_to_axis = Some(true);
                    rows.into_any_element()
                }
                Layout::Measured(rows) => {
                    rows.sync_count(count);
                    rows.content(
                        target,
                        move |i, w, cx| row(i, w, cx).into_any_element(),
                        size,
                        window,
                        cx,
                    )
                }
            }
        });

        let painted = self.0.clone();
        let viewport = self.clone();
        div()
            .overflow_hidden()
            .child(content)
            .on_children_prepainted(move |_, _, _| {
                if let Layout::Measured(rows) = &painted.layout {
                    rows.after_layout(previous_width);
                }
                painted.last_y.set(scroll.offset().y);
            })
            .on_scroll(move |event, _, cx| {
                let previous = viewport.0.last_y.get();
                if let Layout::Measured(rows) = &viewport.0.layout {
                    rows.filter_swipe(event, previous);
                }
                // Let horizontal gestures reach pinned columns and unspent vertical gestures reach the page.
                let scroll = viewport.scroll();
                let y = scroll.offset().y.clamp(-scroll.max_offset().y, Pixels::ZERO);
                if y != previous {
                    viewport.0.last_y.set(y);
                    cx.stop_propagation();
                }
            })
            .id(id)
    }
}

impl Measured {
    // GPUI 0.3's List applies raw Y before bubbling, unlike a Div with restrict_scroll_to_axis.
    // After dropping drift, keep using the filtered offset until the next paint because List
    // coalesces every event in this frame, including the discarded Y.
    fn filter_swipe(&self, event: &ScrollEvent, previous: Pixels) {
        let ScrollDelta::Pixels(mut delta) = event.delta else {
            return;
        };
        let raw_y = delta.y;
        let mut swipe = self.swipe.get();
        swipe.filter(&mut delta, event.touch_phase);
        self.swipe.set(swipe);
        if delta.y != raw_y || self.corrected.get() {
            self.corrected.set(true);
            self.state
                .set_offset_from_scrollbar(point(Pixels::ZERO, previous + delta.y));
        }
    }

    /// Keep measured heights when appending. Inserting at zero into an empty
    /// list would move GPUI's existing anchor past the newly inserted rows.
    fn sync_count(&self, count: usize) {
        let previous = self.state.item_count();
        if count < previous {
            self.state.splice(count..previous, 0);
            self.hinted.set(self.hinted.get().min(count));
        } else if count > previous {
            if previous == 0 {
                self.state.reset(count);
            } else {
                self.state.splice(previous..previous, count - previous);
            }
        }
    }

    fn content(
        &self,
        target: Option<(usize, ScrollStrategy)>,
        row: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
        viewport: Size<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let state = self.state.clone();
        if let Some((index, strategy)) = target {
            if strategy == ScrollStrategy::Top
                || (strategy == ScrollStrategy::Nearest && index <= state.logical_scroll_top().item_ix)
            {
                state.scroll_to(ListOffset {
                    item_ix: index,
                    ..Default::default()
                });
            } else if strategy == ScrollStrategy::Bottom && index + 1 == state.item_count() {
                state.scroll_to_end();
            } else {
                return aligned_list(state, index, strategy, row, viewport, window, cx);
            }
        }
        list(state, row).size_full().into_any_element()
    }

    fn after_layout(&self, previous_width: Pixels) {
        self.corrected.set(false);
        let count = self.state.item_count();
        let previous_count = self.hinted.replace(count);
        // A width change clears all hints. Otherwise only appended rows need them.
        let first = if self.state.viewport_bounds().size.width != previous_width {
            0
        } else {
            previous_count
        };
        // GPUI lays out a contiguous viewport. If it measured the entire new range,
        // rebuilding the height tree would only invalidate those measurements.
        if first < count
            && (self.state.logical_scroll_top().item_ix > first || self.state.bounds_for_item(count - 1).is_none())
        {
            self.state.clone().with_uniform_item_height(self.estimate.get());
        }
    }
}

/// GPUI's measured list takes a top anchor. For a jump that needs space above the
/// target, wait for this frame's viewport and measure backwards just far enough
/// to find that anchor. Hand the same elements back to GPUI for layout and paint.
fn aligned_list(
    state: ListState,
    index: usize,
    strategy: ScrollStrategy,
    row: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    viewport: Size<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let space = size(viewport.width.into(), AvailableSpace::MinContent);
    let mut measured = Vec::new();
    let mut measure = |i| {
        let mut element = row(i, window, cx);
        let height = element.layout_as_root(space, window, cx).height;
        measured.push((i, element));
        height
    };
    let current = state.logical_scroll_top();
    let mut remaining = viewport.height - measure(index);
    if strategy == ScrollStrategy::Center {
        remaining /= 2.;
    }
    let mut first = index;
    while first > 0 && remaining > Pixels::ZERO {
        first -= 1;
        remaining -= measure(first);
        if strategy == ScrollStrategy::Nearest && first == current.item_ix {
            remaining = remaining.min(-current.offset_in_item);
            break;
        }
    }
    state.scroll_to(ListOffset {
        item_ix: first,
        offset_in_item: (-remaining).max(Pixels::ZERO),
    });
    list(state, move |i, window, cx| {
        measured
            .pop_if(|(ix, _)| *ix == i)
            .map_or_else(|| row(i, window, cx), |(_, item)| item)
    })
    .size_full()
    .into_any_element()
}
