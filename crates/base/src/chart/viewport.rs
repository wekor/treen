//! A shareable domain in data coordinates, independent of plot sizes and styles.
use gpui::*;

type Span = (f64, f64);

/// Viewport commands for host keymaps and menus. The context is TreenChartViewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema, Action)]
#[action(namespace = treen)]
pub enum ChartAction {
    /// Move the data cursor to the previous observation.
    PreviousPoint,
    /// Move the data cursor to the next observation.
    NextPoint,
    /// Inspect the first visible observation.
    FirstPoint,
    /// Inspect the last visible observation.
    LastPoint,
    /// Zoom into the horizontal window.
    ZoomIn,
    /// Zoom out on the horizontal axis.
    ZoomOut,
    /// Restore both domains and clear the brush.
    Reset,
    /// Move back half a window.
    Previous,
    /// Move forward half a window.
    Next,
    /// Set the first selection boundary at the cursor.
    StartSelection,
    /// Set the last selection boundary at the cursor.
    EndSelection,
    /// Zoom into the value window.
    ZoomValuesIn,
    /// Zoom out on the value axis.
    ZoomValuesOut,
    /// Display the brushed range.
    ZoomSelection,
    /// Dismiss the selected range.
    ClearSelection,
}

pub(super) fn bind_keys(cx: &mut App) {
    use ChartAction::*;
    cx.bind_keys(
        [
            ("left", PreviousPoint, "TreenChartHorizontal"),
            ("right", NextPoint, "TreenChartHorizontal"),
            ("up", PreviousPoint, "TreenChartVertical"),
            ("down", NextPoint, "TreenChartVertical"),
            ("home", FirstPoint, "TreenChart"),
            ("end", LastPoint, "TreenChart"),
        ]
        .map(|(key, action, context)| KeyBinding::new(key, action, Some(context))),
    );
    cx.bind_keys(
        [
            ("+", ZoomIn),
            ("=", ZoomIn),
            ("-", ZoomOut),
            ("0", Reset),
            ("pageup", Previous),
            ("pagedown", Next),
            ("[", StartSelection),
            ("]", EndSelection),
        ]
        .map(|(key, action)| KeyBinding::new(key, action, Some("TreenChartViewport"))),
    );
}

fn valid((a, b): Span) -> bool {
    a.is_finite() && b.is_finite() && a < b && (b - a).is_finite()
}

#[derive(Clone, Copy)]
struct Drag {
    owner: EntityId,
    start: f64,
    initial: Span,
    select: bool,
    values: Option<(Span, f64)>,
    moved: bool,
}

/// Observable cross-chart state. Use the viewport's accessors to change it.
pub struct ViewportState {
    x: AxisRange,
    y: Option<AxisRange>,
    selection: Option<Span>,
    cursor: Option<(EntityId, f64)>,
    drag: Option<Drag>,
    suppress: Option<EntityId>,
}

#[derive(Clone, Copy)]
struct AxisRange {
    domain: Span,
    range: Span,
    min_span: f64,
}

impl AxisRange {
    fn new(domain: Span) -> Self {
        Self {
            domain,
            range: domain,
            min_span: 0.,
        }
    }

    fn limits(&mut self, size: f64) -> bool {
        if !size.is_finite() || size < 0. || size == self.min_span {
            return false;
        }
        self.min_span = size;
        self.set(self.range);
        true
    }
    fn set(&mut self, range: Span) -> bool {
        if !valid(range) {
            return false;
        }
        let width = (range.1 - range.0).max(self.min_span);
        let range = if range.1 - range.0 < width {
            let center = range.0 + (range.1 - range.0) * 0.5;
            (center - width * 0.5, center + width * 0.5)
        } else {
            range
        };
        let (lo, hi) = self.domain;
        let next = if width >= hi - lo {
            self.domain
        } else if range.0 < lo {
            (lo, lo + width)
        } else if range.1 > hi {
            (hi - width, hi)
        } else {
            range
        };
        if self.range == next || !valid(next) {
            return false;
        }
        self.range = next;
        true
    }
    fn zoom(&mut self, anchor: f64, factor: f64) -> bool {
        if factor <= 0. || !factor.is_finite() || !anchor.is_finite() {
            return false;
        }
        let (a, b) = self.range;
        let p = a + (b - a) * anchor.clamp(0., 1.);
        if (b - a) / factor >= self.domain.1 - self.domain.0 {
            return self.set(self.domain);
        }
        let scale = (1. / factor).max(self.min_span / (b - a));
        self.set((p + (a - p) * scale, p + (b - p) * scale))
    }
}

impl ViewportState {
    fn select(&mut self, range: Option<Span>) -> bool {
        let next = range
            .map(|(a, b)| (a.max(self.x.domain.0), b.min(self.x.domain.1)))
            .filter(|s| valid(*s));
        if self.selection == next {
            return false;
        }
        self.selection = next;
        true
    }
}

/// Shared horizontal data window. Pass the same handle to several charts to link them.
#[derive(Clone)]
pub struct ChartViewport(Entity<ViewportState>);

impl ChartViewport {
    /// Start at the full numeric range. Use Unix milliseconds for dates, row numbers for categories.
    pub fn new(min: f64, max: f64, cx: &mut App) -> Self {
        let domain = if valid((min, max)) { (min, max) } else { (0., 1.) };
        Self(cx.new(|_| ViewportState {
            x: AxisRange::new(domain),
            y: None,
            selection: None,
            cursor: None,
            drag: None,
            suppress: None,
        }))
    }
    /// Observe this entity with GPUI to respond to gestures and programmatic changes.
    pub fn entity(&self) -> &Entity<ViewportState> {
        &self.0
    }
    /// The full navigable interval.
    pub fn domain(&self, cx: &App) -> Span {
        self.0.read(cx).x.domain
    }
    /// The current visible interval, inclusive at both ends.
    pub fn range(&self, cx: &App) -> Span {
        self.0.read(cx).x.range
    }
    /// Visible category and optional primary value windows, in data units.
    pub fn ranges(&self, cx: &App) -> (Span, Option<Span>) {
        let s = self.0.read(cx);
        (s.x.range, s.y.map(|v| v.range))
    }
    /// Limit horizontal magnification in data units. Zero allows any positive span.
    pub fn set_min_span(&self, span: f64, cx: &mut App) {
        self.change(cx, |s| s.x.limits(span));
    }
    /// Enable a shared value window, or pass None to restore each plot's own y domain.
    pub fn set_value_domain(&self, domain: Option<Span>, cx: &mut App) {
        self.change(cx, |s| {
            if domain.is_some_and(|d| !valid(d)) || s.y.map(|v| v.domain) == domain {
                return false;
            }
            s.y = domain.map(AxisRange::new);
            s.drag = None;
            true
        });
    }
    /// Limit vertical magnification after enabling a value domain.
    pub fn set_min_value_span(&self, span: f64, cx: &mut App) {
        self.change(cx, |s| s.y.as_mut().is_some_and(|v| v.limits(span)));
    }
    /// Change only the displayed value interval.
    pub fn set_value_range(&self, min: f64, max: f64, cx: &mut App) {
        self.change(cx, |s| s.y.as_mut().is_some_and(|v| v.set((min, max))));
    }
    /// Zoom only the value interval, anchored at a fraction from its minimum.
    pub fn zoom_values(&self, factor: f64, anchor: f64, cx: &mut App) {
        self.change(cx, |s| s.y.as_mut().is_some_and(|v| v.zoom(anchor, factor)));
    }
    /// Pan the value interval in data units.
    pub fn pan_values(&self, delta: f64, cx: &mut App) {
        self.change(cx, |s| {
            s.y.as_mut()
                .is_some_and(|v| v.set((v.range.0 + delta, v.range.1 + delta)))
        });
    }
    /// The interval selected with Shift-drag.
    pub fn selection(&self, cx: &App) -> Option<Span> {
        self.0.read(cx).selection
    }
    /// The x value currently being inspected with the pointer or keyboard.
    pub fn cursor(&self, cx: &App) -> Option<f64> {
        self.0.read(cx).cursor.map(|c| c.1)
    }

    fn change(&self, cx: &mut App, f: impl FnOnce(&mut ViewportState) -> bool) {
        self.0.update(cx, |s, cx| {
            if f(s) {
                cx.notify()
            }
        });
    }

    /// Replace the bounds, following a live tail if the old range was pinned to it.
    pub fn set_domain(&self, min: f64, max: f64, cx: &mut App) {
        if !valid((min, max)) {
            return;
        }
        self.change(cx, |s| {
            if s.x.domain == (min, max) {
                return false;
            }
            let all = s.x.range == s.x.domain;
            let tail = s.x.range.1 == s.x.domain.1;
            s.x.domain = (min, max);
            let next = if all {
                s.x.domain
            } else if tail {
                (max - (s.x.range.1 - s.x.range.0), max)
            } else {
                s.x.range
            };
            s.x.set(next);
            s.select(s.selection);
            s.cursor = s.cursor.filter(|c| (min..=max).contains(&c.1));
            s.drag = None;
            true
        });
    }
    /// Display an interval. Clamp to the domain without changing its width if possible.
    pub fn set_range(&self, min: f64, max: f64, cx: &mut App) {
        self.change(cx, |s| s.x.set((min, max)));
    }
    /// Zoom by a positive factor around a fraction of the current view.
    pub fn zoom(&self, factor: f64, anchor: f64, cx: &mut App) {
        self.change(cx, |s| s.x.zoom(anchor, factor));
    }
    /// Move the visible interval by a distance in data units.
    pub fn pan(&self, delta: f64, cx: &mut App) {
        self.change(cx, |s| s.x.set((s.x.range.0 + delta, s.x.range.1 + delta)));
    }
    /// Set or clear the brush without changing the visible range.
    pub fn set_selection(&self, range: Option<Span>, cx: &mut App) {
        self.change(cx, |s| s.select(range));
    }
    /// Restore the full extent and clear the selected interval.
    pub fn reset(&self, cx: &mut App) {
        self.change(cx, |s| {
            s.drag = None;
            s.x.set(s.x.domain) | s.select(None) | s.y.as_mut().is_some_and(|y| y.set(y.domain))
        });
    }

    /// Report a local cursor. Leaving a sibling must not clear a newer cursor.
    pub fn inspect(&self, owner: EntityId, x: Option<f64>, cx: &mut App) {
        self.change(cx, |s| {
            if x.is_none() && s.cursor.is_none_or(|c| c.0 != owner) {
                return false;
            }
            let next = x.filter(|x| x.is_finite()).map(|x| (owner, x));
            if s.cursor == next {
                return false;
            }
            s.cursor = next;
            true
        });
    }
    /// Last drag consumed the release. A new pointer press clears this flag.
    pub fn consumed(&self, owner: EntityId, cx: &App) -> bool {
        self.0.read(cx).suppress == Some(owner)
    }

    /// Install shortcuts on the focusable chart root.
    pub fn bind_keys(&self, root: &mut Stateful<Div>) {
        let view = self.clone();
        root.interactivity().on_action(move |action: &ChartAction, _, cx| {
            use ChartAction::*;
            let (a, b) = view.range(cx);
            match action {
                PreviousPoint | NextPoint | FirstPoint | LastPoint => cx.propagate(),
                ZoomIn => view.zoom(1.5, 0.5, cx),
                ZoomOut => view.zoom(1. / 1.5, 0.5, cx),
                Reset => view.reset(cx),
                Previous => view.pan((a - b) * 0.5, cx),
                Next => view.pan((b - a) * 0.5, cx),
                StartSelection | EndSelection => {
                    let Some(x) = view.cursor(cx) else {
                        return cx.propagate();
                    };
                    let (lo, hi) = view.selection(cx).unwrap_or((a, b));
                    let pair = if *action == StartSelection { (x, hi) } else { (lo, x) };
                    view.set_selection(Some((pair.0.min(pair.1), pair.0.max(pair.1))), cx);
                }
                ZoomValuesIn => view.zoom_values(1.5, 0.5, cx),
                ZoomValuesOut => view.zoom_values(1. / 1.5, 0.5, cx),
                ZoomSelection => {
                    if let Some((a, b)) = view.selection(cx) {
                        view.set_range(a, b, cx)
                    } else {
                        cx.propagate()
                    }
                }
                ClearSelection => view.set_selection(None, cx),
            }
        });
    }

    /// Bind gestures to the plot only. Plain scrolling belongs to the surrounding page.
    pub fn bind_pointer(&self, owner: EntityId, hit: Hitbox, axis: Axis, window: &mut Window) {
        self.bind_oriented_pointer(owner, hit, axis, false, window)
    }

    /// Bind gestures with an optional reversed value axis, preserving the zoom anchor.
    pub fn bind_oriented_pointer(&self, owner: EntityId, hit: Hitbox, axis: Axis, reversed: bool, window: &mut Window) {
        let length = f64::from(f32::from(hit.bounds.size.along(axis)));
        if length <= 0. {
            return;
        }
        let origin = hit.bounds.origin.along(axis);
        let fraction = move |at: Point<Pixels>| (f64::from(f32::from(at.along(axis) - origin)) / length).clamp(0., 1.);
        let view = self.clone();
        let cross = axis.invert();
        let base = hit.bounds.origin.along(cross);
        let size = f64::from(f32::from(hit.bounds.size.along(cross))).max(1.);
        let value = move |p: Point<Pixels>| {
            let fraction = (f64::from(f32::from(p.along(cross) - base)) / size).clamp(0., 1.);
            if (cross == Axis::Vertical) != reversed {
                1. - fraction
            } else {
                fraction
            }
        };
        let scroll = hit.clone();
        window.on_mouse_event(move |event: &ScrollEvent, phase, w, cx| {
            if phase == DispatchPhase::Bubble
                && (event.modifiers.control || event.modifiers.platform)
                && scroll.should_handle_scroll(w)
            {
                let d = f64::from(f32::from(event.delta.pixel_delta(px(24.)).y));
                if d != 0. {
                    let factor = (d * 0.01).clamp(-2., 2.).exp();
                    view.change(cx, |s| {
                        let x = (!event.modifiers.alt || s.y.is_none()) && s.x.zoom(fraction(event.position), factor);
                        x | s.y.as_mut().is_some_and(|v| v.zoom(value(event.position), factor))
                    });
                    cx.stop_propagation();
                }
            }
        });
        let view = self.clone();
        let pinch = hit.clone();
        window.on_mouse_event(move |event: &PinchEvent, phase, w, cx| {
            if phase == DispatchPhase::Bubble && pinch.is_hovered_at(event.position, w) {
                let factor = 1. + f64::from(event.delta);
                view.change(cx, |s| {
                    s.x.zoom(fraction(event.position), factor)
                        | s.y.as_mut().is_some_and(|v| v.zoom(value(event.position), factor))
                });
                cx.stop_propagation();
            }
        });
        let view = self.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, w, cx| {
            if phase == DispatchPhase::Bubble && event.button == MouseButton::Left && hit.is_hovered(w) {
                view.change(cx, |s| {
                    s.suppress = None;
                    s.drag = Some(Drag {
                        owner,
                        start: fraction(event.position),
                        initial: s.x.range,
                        values: s.y.map(|y| (y.range, value(event.position))),
                        select: event.modifiers.shift,
                        moved: false,
                    });
                    false
                });
            }
        });
        let view = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase != DispatchPhase::Capture || view.0.read(cx).drag.is_none_or(|d| d.owner != owner) {
                return;
            }
            view.change(cx, |s| {
                let mut drag = s.drag.unwrap();
                if event.pressed_button != Some(MouseButton::Left) {
                    s.drag = None;
                    return false;
                }
                let at = fraction(event.position);
                if !drag.moved
                    && (at - drag.start).abs() * length < 3.
                    && (drag.select
                        || drag
                            .values
                            .is_none_or(|(_, p)| (p - value(event.position)).abs() * size < 3.))
                {
                    return false;
                }
                drag.moved = true;
                s.drag = Some(drag);
                s.suppress = Some(owner);
                let (a, b) = drag.initial;
                let width = b - a;
                if drag.select {
                    s.select(Some((a + width * at.min(drag.start), a + width * at.max(drag.start))))
                } else {
                    let dx = (drag.start - at) * width;
                    s.x.set((a + dx, b + dx))
                        | s.y.as_mut().zip(drag.values).is_some_and(|(v, ((lo, hi), start))| {
                            let dy = (start - value(event.position)) * (hi - lo);
                            v.set((lo + dy, hi + dy))
                        })
                }
            });
        });
        let view = self.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture
                && event.button == MouseButton::Left
                && view.0.read(cx).drag.is_some_and(|d| d.owner == owner)
            {
                view.change(cx, |s| {
                    s.drag = None;
                    false
                });
            }
        });
    }
}
