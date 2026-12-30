//! Chart geometry and the data cursor shared by the pointer, keyboard and assistive technology.
//!
//! [`ValueAxis`] and [`CategoryAxis`] map data to fractions of the plot. [`stack`] accumulates
//! series and [`monotone_controls`] smooths a line without overshooting its points.
//! [`pie_layout`] divides a circle and [`SankeyGraph::layout`] lays out a flow diagram.
//! [`ChartCursor`] holds the active category. Bind it to a root with [`keyed_chart_root`].

mod axis;
mod scale;
#[cfg(feature = "decimal")]
pub use scale::Decimal;
pub use scale::{BandScale, ChartScale, LinearScale, OrdinalScale, PointScale, ScaleValue};
mod viewport;
pub use viewport::{ChartAction, ChartViewport, ViewportState};
mod polar;
mod sankey;
#[cfg(test)]
mod tests;

pub use axis::{CategoryAxis, ValueAxis, extent, monotone_controls, stack};
pub use polar::{PieSlice, from_circle, on_circle, pie_layout, segment_layout, slice_at};
pub use sankey::{Sankey, SankeyAlign, SankeyGraph, SankeyLink, SankeyNode, SankeyOptions, SankeyValueScale};

use std::{cell::Cell, rc::Rc};

use crate::{PopupAction, Step};
use gpui::prelude::FluentBuilder as _;
use gpui::*;

const CONTEXT: &str = "TreenChart";

pub(crate) fn bind_keys(cx: &mut App) {
    viewport::bind_keys(cx);
    cx.bind_keys([KeyBinding::new("escape", PopupAction::Dismiss, Some(CONTEXT))]);
}

/// The category under the pointer or the keyboard cursor.
#[derive(Debug, Default)]
pub struct ChartCursor {
    owner: Option<EntityId>,
    pointer_owner: Option<EntityId>,
    active: Option<usize>,
    keyboard: bool,
    /// Only keyboard navigation follows a row across changes to the data.
    row_id: Option<ElementId>,
    /// The category last reported under the pointer.
    pointer: Option<usize>,
    pointer_series: Option<usize>,
    series: Option<usize>,
}

impl ChartCursor {
    // Invalidate the owning view directly, before another event can use stale
    // key destinations. Keep notifying observers of the public cursor too.
    fn changed(&self, cx: &mut Context<Self>) {
        if let Some(owner) = self.pointer_owner.filter(|_| !self.keyboard).or(self.owner) {
            App::notify(cx, owner);
        }
        cx.notify();
    }

    /// Route pointer-only changes to a separate overlay. Keyboard input still
    /// invalidates the chart, including its navigation destinations.
    pub fn set_pointer_owner(&mut self, owner: Option<EntityId>) {
        self.pointer_owner = owner;
    }

    /// The category proposed by the latest input, before any host-controlled override.
    pub fn active(&self) -> Option<usize> {
        self.active
    }

    /// The category to display, hiding a keyboard cursor while focus is elsewhere.
    pub fn visible(&self, focused: bool) -> Option<usize> {
        self.active.filter(|_| focused || !self.keyboard)
    }

    /// The category last reported by a pointer event or a layout change.
    pub fn pointer(&self) -> Option<usize> {
        self.pointer
    }

    /// Follow the pointer. `None` clears a pointer cursor and leaves a keyboard cursor in place.
    /// Reporting the same category again changes nothing, so a pointer resting on the chart
    /// does not take the cursor back from the keyboard.
    pub fn hover(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        self.hover_mark(index, None, cx);
    }

    /// The hovered series within the active row. Keyboard navigation addresses a row.
    pub fn series(&self) -> Option<usize> {
        self.series
    }

    /// Adopt a controlled series without synthesizing pointer input.
    pub fn set_series(&mut self, series: Option<usize>) {
        self.series = self.active.and(series);
    }
    /// The last pointer position as a row and optional series.
    pub fn pointer_mark(&self) -> (Option<usize>, Option<usize>) {
        (self.pointer, self.pointer_series)
    }

    /// Follow an individual mark, including changes of series within one category.
    pub fn hover_mark(&mut self, index: Option<usize>, series: Option<usize>, cx: &mut Context<Self>) {
        let series = index.and(series);
        if self.pointer_mark() == (index, series) {
            return;
        }
        self.pointer = index;
        self.pointer_series = series;
        if index.is_none() && self.keyboard {
            return;
        }
        if self.active != index || self.series != series || self.keyboard {
            self.active = index;
            self.series = series;
            self.keyboard = false;
            self.row_id = None;
            self.changed(cx);
        }
    }

    /// Refresh the hit test after layout without taking over a keyboard selection.
    pub fn sync_pointer(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        self.sync_mark(index, None, cx)
    }

    /// Synchronize the precise mark under a stationary pointer.
    pub fn sync_mark(&mut self, index: Option<usize>, series: Option<usize>, cx: &mut Context<Self>) {
        if self.keyboard {
            self.pointer = index;
            self.pointer_series = index.and(series);
        } else {
            self.hover_mark(index, series, cx);
        }
    }

    fn reconcile(&mut self, len: usize, key: &impl Fn(usize) -> Option<ElementId>) {
        self.pointer = self.pointer.filter(|&i| i < len);
        if self.pointer.is_none() {
            self.pointer_series = None;
        }
        let Some(index) = self.active else { return };
        self.active = match &self.row_id {
            None => (index < len).then_some(index),
            Some(id) if index < len && key(index).as_ref() == Some(id) => Some(index),
            Some(id) => {
                // Don't guess which duplicate to follow when the old row has moved.
                let mut matches = (0..len).filter(|&i| key(i).as_ref() == Some(id));
                let first = matches.next();
                first.filter(|_| matches.next().is_none())
            }
        };
        if self.active.is_none() {
            self.series = None;
            self.keyboard = false;
            self.row_id = None;
        }
    }

    // GPUI redraws dirty views before dispatching a key. Keep only the rows
    // reachable from this frame's cursor, even for a very long axis.
    fn destinations(
        current: Option<usize>,
        len: usize,
        key: impl Fn(usize) -> Option<ElementId>,
    ) -> impl Fn(Step) -> (usize, Option<ElementId>) + 'static {
        let target = |step: Step| {
            let index = step.bounded(len, current).expect("a focusable chart has rows");
            (index, key(index))
        };
        let previous = target(Step::Previous);
        let next = target(Step::Next);
        let first = target(Step::First);
        let last = target(Step::Last);
        move |step| match step {
            Step::Previous => previous.clone(),
            Step::Next => next.clone(),
            Step::First => first.clone(),
            Step::Last => last.clone(),
        }
    }

    fn select(&mut self, index: usize, row_id: Option<ElementId>, cx: &mut Context<Self>) {
        self.active = Some(index);
        self.series = None;
        self.row_id = row_id;
        self.keyboard = true;
        self.changed(cx);
    }

    fn clear(&mut self, cx: &mut Context<Self>) -> bool {
        let shown = self.active.take().is_some();
        self.series = None;
        self.keyboard = false;
        self.row_id = None;
        if shown {
            self.changed(cx);
        }
        shown
    }
}

/// A chart root with its cursor. Read [`Self::active`] during the same render.
pub struct ChartRoot {
    /// The labelled element. Add the plot as a child.
    pub root: Stateful<Div>,
    /// Keep this token with the plot until paint so sibling charts can detect ID collisions.
    pub mount: ChartMount,
    /// Pass pointer positions to [`ChartCursor::hover`].
    pub cursor: Entity<ChartCursor>,
    /// The category to highlight in this frame.
    pub active: Option<usize>,
    /// A particular series at the active row, if the pointer hit a mark.
    pub active_series: Option<usize>,
    /// Whether the keyboard placed the cursor.
    pub focus_visible: bool,
    /// Whether the chart currently owns keyboard focus.
    pub focused: bool,
}

/// A frame-local claim on a chart ID. Drop it with the plot, before the next render.
#[derive(Clone, Default)]
pub struct ChartMount(Rc<Cell<usize>>);

#[derive(Clone)]
struct ChartState {
    mount: ChartMount,
    cursor: Entity<ChartCursor>,
    focus: Option<FocusHandle>,
}

impl ChartState {
    #[inline]
    fn for_element(id: &mut ElementId, enabled: bool, tab_stop: bool, window: &mut Window, cx: &mut App) -> Self {
        let mut duplicate = false;
        loop {
            let result = window.with_global_id(id.clone(), |scoped, window| {
                window.with_element_state(scoped, |previous: Option<Self>, window| {
                    if cfg!(debug_assertions) && duplicate && previous.is_none() {
                        eprintln!("Duplicate chart ID resolved as {id:?}. Give siblings stable IDs to retain selections across reordering.");
                    }
                    let mut state = previous.unwrap_or_else(|| Self {
                        cursor: cx.new(|_| ChartCursor {
                            owner: Some(window.current_view()),
                            ..ChartCursor::default()
                        }),
                        mount: ChartMount::default(),
                        focus: None,
                    });
                    // Only the element state survives between frames. A second live plot
                    // with this scoped ID would otherwise share focus and fight over hover.
                    let mount = &state.mount.0;
                    if Rc::strong_count(mount) > 1 {
                        let next = mount.get() + 1;
                        mount.set(next);
                        return (Err(next), state);
                    }
                    mount.set(0);
                    if enabled {
                        let focus=state.focus.get_or_insert_with(||cx.focus_handle().tab_stop(tab_stop));
                        if focus.tab_stop!=tab_stop {*focus=focus.clone().tab_stop(tab_stop);}
                    } else {
                        state.focus = None;
                    }
                    (Ok(state.clone()), state)
                })
            });
            match result {
                Ok(state) => return state,
                Err(next) => {
                    duplicate = true;
                    *id = (id.clone(), format!("treen-chart-{next}")).into();
                }
            }
        }
    }
}

/// Label a chart and let arrow keys move a cursor through `len` categories.
///
/// Left and Right move by one category, Home and End jump to either end and Escape hides
/// the cursor. A keyboard cursor is hidden while the chart is not focused. An empty or
/// non-interactive chart is an image that takes no focus.
///
/// Return a unique key for each row to follow the selection across reordering.
/// Removing the keyed row clears the selection. Pass `|_| None` to track positions.
/// The lookup is used only during render and can borrow the chart's rows.
#[inline]
pub fn keyed_chart_root(
    id: impl Into<ElementId>,
    label: Option<SharedString>,
    len: usize,
    interactive: bool,
    key: impl Fn(usize) -> Option<ElementId>,
    window: &mut Window,
    cx: &mut App,
) -> ChartRoot {
    chart_root_on_axis(
        id,
        label,
        if interactive { len } else { 0 },
        Axis::Horizontal,
        key,
        window,
        cx,
    )
}

/// Like [`keyed_chart_root`], with navigation along the given category axis.
/// Pass zero destinations to disable interaction. Vertical categories use Up and Down.
pub fn chart_root_on_axis(
    id: impl Into<ElementId>,
    label: Option<SharedString>,
    len: usize,
    axis: Axis,
    key: impl Fn(usize) -> Option<ElementId>,
    window: &mut Window,
    cx: &mut App,
) -> ChartRoot {
    navigable_chart_root(
        id,
        label,
        ChartNavigation {
            len,
            axis,
            selected: None,
        },
        key,
        window,
        cx,
    )
}

/// Keyboard navigation parameters for charts with an optional host-controlled selection.
pub struct ChartNavigation {
    /// Number of selectable items. Zero disables interaction.
    pub len: usize,
    /// Axis used by the arrow keys.
    pub axis: Axis,
    /// When controlled, navigate from the host's row. `Some(None)` explicitly clears the row.
    pub selected: Option<Option<usize>>,
}

/// Like [`chart_root_on_axis`], allowing the host to set the starting point for keyboard navigation.
pub fn navigable_chart_root(
    id: impl Into<ElementId>,
    label: Option<SharedString>,
    navigation: ChartNavigation,
    key: impl Fn(usize) -> Option<ElementId>,
    window: &mut Window,
    cx: &mut App,
) -> ChartRoot {
    ChartSlot::new(id.into(), navigation.len > 0, true, window, cx).root(label, navigation, key, window, cx)
}

/// A unique mounted identity for charts that need scoped state before computing their geometry.
pub struct ChartSlot {
    id: ElementId,
    state: ChartState,
    focus_empty: bool,
    live_key: Option<Rc<dyn Fn(usize) -> Option<ElementId>>>,
}

impl ChartSlot {
    /// Claim an ID for this frame before reading any per-chart caches.
    pub fn new(mut id: ElementId, interactive: bool, tab_stop: bool, window: &mut Window, cx: &mut App) -> Self {
        let state = ChartState::for_element(&mut id, interactive, tab_stop, window, cx);
        Self {
            id,
            state,
            focus_empty: false,
            live_key: None,
        }
    }

    /// Supply a current key lookup when a pointer overlay can move independently
    /// of a focused root. This keeps navigation anchored to the live cursor.
    pub fn live_keys(&mut self, lookup: impl Fn(usize) -> Option<ElementId> + 'static) {
        self.live_key = Some(Rc::new(lookup));
    }

    /// Keep zoom and pan controls reachable when the visible range has no observations.
    pub fn keep_focus_when_empty(&mut self) {
        self.focus_empty = true;
    }

    /// The scoped ID, including a disambiguator for duplicate siblings.
    pub fn id(&self) -> &ElementId {
        &self.id
    }

    /// A visible cursor needs the current data even when a transition is in flight.
    pub fn is_inspecting(&self, window: &Window, cx: &App) -> bool {
        let cursor = self.state.cursor.read(cx);
        self.state
            .focus
            .as_ref()
            .is_some_and(|focus| cursor.visible(focus.is_focused(window)).is_some())
    }

    /// Transfer the claim to the chart root until paint.
    pub fn root(
        self,
        label: Option<SharedString>,
        navigation: ChartNavigation,
        key: impl Fn(usize) -> Option<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> ChartRoot {
        let ChartNavigation { len, axis, selected } = navigation;
        let id = self.id;
        let ChartState { cursor, focus, mount } = self.state;
        let focus = focus.filter(|_| len > 0 || self.focus_empty);
        let owner = Some(window.current_view());
        let mut state = cursor.read(cx);
        if state.owner != owner
            || state.pointer_owner.is_some()
            || state.row_id.is_some()
            || state.active.is_some_and(|i| i >= len)
            || state.pointer.is_some_and(|i| i >= len)
        {
            cursor.update(cx, |state, _| {
                state.owner = owner;
                state.pointer_owner = None;
                state.reconcile(len, &key);
            });
            state = cursor.read(cx);
        }
        let root = div().id(id).when_some(label, |d, label| d.aria_label(label));
        let Some(focus) = focus else {
            return ChartRoot {
                root: root.role(Role::Image),
                mount,
                cursor,
                active: None,
                active_series: None,
                focus_visible: false,
                focused: false,
            };
        };
        let focused = focus.is_focused(window);
        let active = state.visible(focused);
        let active_series = active.and(state.series);
        let start = selected.unwrap_or(state.active).filter(|&i| i < len);
        // Read the user's proposal first, then use the controlled row as the origin
        // for the next command, including dismissal and repeated arrow presses.
        if selected.is_some() && (start != state.active || state.keyboard) {
            cursor.update(cx, |state, _| {
                state.active = start;
                state.row_id = None;
                state.keyboard = false;
            });
        }
        let root = root
            .role(Role::Figure)
            .track_focus(&focus)
            .when(focused && len > 0, |root| {
                let destination = ChartCursor::destinations(start, len, key);
                let keys = cursor.clone();
                let dismiss = cursor.clone();
                let context = match axis {
                    Axis::Horizontal => "TreenChart TreenChartHorizontal",
                    Axis::Vertical => "TreenChart TreenChartVertical",
                };
                root.key_context(context)
                    .on_action(move |action: &ChartAction, window, cx| {
                        let step = match action {
                            ChartAction::PreviousPoint => Step::Previous,
                            ChartAction::NextPoint => Step::Next,
                            ChartAction::FirstPoint => Step::First,
                            ChartAction::LastPoint => Step::Last,
                            _ => return cx.propagate(),
                        };
                        let (index, id) = if let Some(key) = &self.live_key {
                            let index = step.bounded(len, keys.read(cx).active()).unwrap();
                            (index, key(index))
                        } else {
                            destination(step)
                        };
                        keys.update(cx, |cursor, cx| cursor.select(index, id, cx));
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    // Let a second Escape reach a surrounding dialog or notification layer.
                    .on_action(move |action: &PopupAction, _, cx| {
                        if *action != PopupAction::Dismiss || !dismiss.update(cx, ChartCursor::clear) {
                            cx.propagate();
                        }
                    })
            });
        ChartRoot {
            root,
            mount,
            cursor,
            active,
            active_series,
            focused,
            focus_visible: focused && window.last_input_was_keyboard(),
        }
    }
}

/// The active category as a node assistive technology follows while the chart keeps focus.
pub fn chart_datum(id: impl Into<ElementId>, description: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::ListItem)
        .aria_label(description.into())
        .aria_active_descendant()
}
