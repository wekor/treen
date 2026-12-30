//! Bind one plot to a shared viewport in x coordinates, never in window pixels.
use super::{AxisOptions, ChartNumber, ChartValue};
use crate::{
    ActiveTheme as _,
    chart::{Activate, ChartViewport, view::capture},
};
use gpui::*;
use treen_base::chart::ChartRoot;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

// A replayed panel can publish many pointer positions between two builds.
// Both the observer and the next build must see the last published position.
struct Publication {
    view: ChartViewport,
    last: Cell<Option<f64>>,
    x: RefCell<Vec<f64>>,
    origin: Cell<Option<ChartNumber>>,
}

// Reconstruct just the published point, including on cached pointer updates.
fn published_x(x: &[f64], index: usize, origin: Option<ChartNumber>) -> Option<f64> {
    let &v = x.get(index)?;
    Some(ChartNumber::restore(origin, v).into_chart_value())
}

struct Watch {
    key: (EntityId, Option<EntityId>, EntityId, bool),
    _range: Subscription,
    _cursor: Option<Subscription>,
}

pub(crate) struct Link {
    pub(super) view: ChartViewport,
    pub(super) x: Vec<f64>,
    // Row builders expose source coordinates. Explicitly relative layer streams
    // already share a viewport in displacement units.
    pub(super) row_origins: (Option<ChartNumber>, Option<ChartNumber>),
    pub(super) owner: Option<EntityId>,
    pub(super) hit: Option<Hitbox>,
    publication: Option<(EntityId, Rc<Publication>)>,
    pub(super) overlay: bool,
    cursor: Option<Entity<treen_base::chart::ChartCursor>>,
}

impl AxisOptions {
    pub(super) fn linked(&self) -> bool {
        self.extras.as_ref().is_some_and(|e| e.link.is_some())
    }

    pub(super) fn bind_viewport(&mut self, cx: &mut App) {
        let Some(extra) = self.extras.as_mut() else {
            return;
        };
        let Some(link) = &extra.link else {
            return;
        };
        let (range, value) = link.view.ranges(cx);
        let translate = |(a, b), origin: Option<ChartNumber>| {
            origin.map_or((a, b), |o| {
                (ChartNumber::Float(a).offset(o), ChartNumber::Float(b).offset(o))
            })
        };
        extra.x_domain = Some(translate(range, link.row_origins.0));
        if let Some(y) = value.filter(|v| !extra.log || v.0 > 0.) {
            self.domain = Some(translate(y, link.row_origins.1));
        }
        if extra.x.is_none() && self.len > 0 {
            extra.x = Some((0..self.len).map(|i| i as f64).collect());
        }
    }
}

impl Link {
    pub(crate) fn new(view: ChartViewport) -> Self {
        Self {
            view,
            x: Vec::new(),
            row_origins: (None, None),
            owner: None,
            hit: None,
            publication: None,
            overlay: false,
            cursor: None,
        }
    }

    pub(super) fn bind(
        &mut self,
        root: &mut ChartRoot,
        activate: &mut Option<Activate>,
        enabled: bool,
        controlled: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let owner = root.cursor.entity_id();
        let current = root
            .active
            .filter(|_| enabled)
            .and_then(|i| published_x(&self.x, i, self.row_origins.0));
        let publication = window.with_global_id(("viewport-cursor", owner).into(), |id, w| {
            w.with_element_state(id, |old: Option<Rc<Publication>>, _| {
                let state = match old {
                    Some(state) if state.view.entity() == self.view.entity() => state,
                    previous => {
                        if let Some(prev) = previous.filter(|p| p.last.get().is_some()) {
                            cx.defer(move |cx| prev.view.inspect(owner, None, cx));
                        }
                        Rc::new(Publication {
                            view: self.view.clone(),
                            last: Cell::new(None),
                            x: Default::default(),
                            origin: Cell::new(None),
                        })
                    }
                };
                (state.clone(), state)
            })
        });
        if publication.last.replace(current) != current {
            let view = self.view.clone();
            cx.defer(move |cx| view.inspect(owner, current, cx));
        }
        self.publication = Some((owner, publication));
        if !enabled {
            return;
        }
        if !controlled {
            self.cursor = Some(root.cursor.clone());
        }
        self.owner = Some(owner);
        self.view.bind_keys(&mut root.root);
        if let Some(handler) = activate.take() {
            let view = self.view.clone();
            *activate = Some(Box::new(move |item, w, cx| {
                if w.last_input_was_keyboard() || !view.consumed(owner, cx) {
                    handler(item, w, cx);
                }
            }));
        }
    }

    pub(super) fn paint(
        &mut self,
        plot: Bounds<Pixels>,
        axis: Axis,
        linked_cursor: bool,
        reverse: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let (Some(owner), Some(hit)) = (self.owner, self.hit.take()) {
            self.view.bind_oriented_pointer(owner, hit, axis, reverse, window);
        }
        let guide = Guide {
            view: self.view.clone(),
            plot,
            axis,
            linked_cursor,
            local: self.cursor.clone().filter(|_| self.overlay),
            mask: window.content_mask(),
        };
        let Some((id, publication)) = self.publication.take() else {
            return guide.paint(window, cx);
        };
        let panel = window.current_view();
        let parent = capture(&guide, panel, cx);
        let source = self.view.entity();
        // Uncached panels, including screen-reader frames, rebuild their children
        // on every draw. Forward cursor input before that draw to avoid a second
        // full accessibility tree just to publish the linked guide.
        let cursor = self.cursor.take().filter(|_| parent.is_none() || self.overlay);
        let key = (panel, parent, source.entity_id(), cursor.is_some());
        publication.origin.set(self.row_origins.0);
        *publication.x.borrow_mut() = if cursor.is_some() {
            std::mem::take(&mut self.x)
        } else {
            Vec::new()
        };
        window.with_global_id((ElementId::View(id), "chart-view").into(), |id, w| {
            w.with_element_state(id, |old: Option<Watch>, _| {
                let state = old.filter(|s| s.key == key).unwrap_or_else(|| {
                    let view = self.view.clone();
                    let mut range = view.ranges(cx);
                    let sub = cx.observe(source, move |_, cx| {
                        let current = view.ranges(cx);
                        let geometry = std::mem::replace(&mut range, current) != current;
                        cx.notify(if geometry { panel } else { parent.unwrap_or(panel) });
                    });
                    let cursor = cursor.map(|cursor| {
                        cx.observe(&cursor, move |cursor, cx| {
                            let current = cursor
                                .read(cx)
                                .active()
                                .and_then(|i| published_x(&publication.x.borrow(), i, publication.origin.get()));
                            publication.last.set(current);
                            publication.view.inspect(cursor.entity_id(), current, cx);
                        })
                    });
                    Watch {
                        key,
                        _range: sub,
                        _cursor: cursor,
                    }
                });
                ((), state)
            })
        });
        if parent.is_none() {
            guide.paint(window, cx);
        }
    }
}

#[derive(Clone)]
pub(in crate::chart) struct Guide {
    view: ChartViewport,
    plot: Bounds<Pixels>,
    axis: Axis,
    linked_cursor: bool,
    mask: ContentMask<Pixels>,
    local: Option<Entity<treen_base::chart::ChartCursor>>,
}
impl Guide {
    pub(in crate::chart) fn paint(&self, window: &mut Window, cx: &App) {
        window.with_content_mask(Some(self.mask), |window| self.draw(window, cx));
    }
    fn draw(&self, window: &mut Window, cx: &App) {
        let (plot, axis, linked_cursor) = (self.plot, self.axis, self.linked_cursor);
        let (lo, hi) = self.view.range(cx);
        let coord = |x: f64| plot.origin.along(axis) + plot.size.along(axis) * ((x - lo) / (hi - lo)) as f32;
        let band = |a, b| {
            Bounds::from_corners(
                plot.origin.apply_along(axis, |_| a),
                plot.bottom_right().apply_along(axis, |_| b),
            )
        };
        if let Some((a, b)) = self.view.selection(cx)
            && a < hi
            && b > lo
        {
            window.paint_quad(fill(
                band(coord(a.max(lo)), coord(b.min(hi))),
                cx.theme().chart_1.opacity(0.16),
            ));
        }
        if linked_cursor
            && self.local.as_ref().is_none_or(|c| c.read(cx).visible(false).is_none())
            && let Some(x) = self.view.cursor(cx)
            && (lo..=hi).contains(&x)
        {
            let p = coord(x);
            window.paint_quad(fill(band(p, p + px(1.)), cx.theme().muted_foreground));
        }
    }
}
