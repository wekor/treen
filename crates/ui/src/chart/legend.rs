//! Interactive legends share Base checkbox activation, focus and accessibility.
//! No persistent state is created for ordinary legends.

use super::{
    ChartFill,
    parts::{Legend, LegendLayout, Swatch, legend},
};
use crate::ActiveTheme as _;
use gpui::*;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

/// One entry passed to a custom legend renderer.
pub struct ChartLegendItem {
    /// Stable series or row key. Defaults to the name for uniquely named items.
    pub id: ElementId,
    /// Position in the full legend before filtering.
    pub index: usize,
    /// Series, part or reference name.
    pub name: SharedString,
    /// Color or fill of this item.
    pub fill: ChartFill,
    /// Whether the corresponding mark is currently shown.
    pub visible: bool,
}

/// A proposed legend change. Use the index to update a controlled hidden set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartLegendChange {
    /// Zero-based position in the original legend.
    pub index: usize,
    /// Requested visibility.
    pub visible: bool,
}

type Listener = Rc<dyn Fn(&ChartLegendChange, &mut Window, &mut App)>;
type Toggle = Rc<dyn Fn(&ElementId, bool, &mut Window, &mut App)>;
type Item = Box<dyn Fn(&ChartLegendItem, &mut Window, &mut App) -> AnyElement>;

#[derive(Default)]
pub(super) struct Settings {
    pub(super) interactive: bool,
    pub(super) hidden: Option<HashSet<usize>>,
    pub(super) hidden_ids: Option<HashSet<ElementId>>,
    pub(super) toggle: Option<Toggle>,
    pub(super) changed: Option<Listener>,
    pub(super) item: Option<Item>,
    pub(super) height: Option<Pixels>,
}

#[derive(Default)]
pub(super) struct Controls(Option<Box<Settings>>);

pub(super) struct Prepared {
    pub(super) legend: Option<Legend>,
    hidden: HashSet<usize>,
}

impl Prepared {
    pub(super) fn visible(&self, i: usize) -> bool {
        !self.hidden.contains(&i)
    }
}

impl Controls {
    pub(super) fn edit(&mut self) -> &mut Settings {
        self.0.get_or_insert_with(Default::default)
    }
    pub(super) fn enabled(&self) -> bool {
        self.0.is_some()
    }

    pub(super) fn prepare(
        &mut self,
        id: Option<&ElementId>,
        layout: LegendLayout,
        shown: bool,
        entries: impl IntoIterator<Item = (Option<ElementId>, SharedString, Swatch)>,
        window: &mut Window,
        cx: &mut App,
    ) -> Prepared {
        let settings = self.edit();
        let controlled = settings.hidden.is_some() || settings.hidden_ids.is_some();
        let interactive = settings.interactive && id.is_some();
        let saved = if let Some(id) = id.filter(|_| interactive && !controlled) {
            window.with_global_id((id.clone(), "legend").into(), |id, window| {
                window.with_element_state(id, |old: Option<Rc<RefCell<HashSet<ElementId>>>>, _| {
                    let set = old.unwrap_or_default();
                    (set.clone(), set)
                })
            })
        } else {
            Rc::default()
        };
        let mut counts = HashMap::new();
        let mut hidden = settings.hidden.take().unwrap_or_default();
        let entries: Vec<_> = entries
            .into_iter()
            .enumerate()
            .map(|(index, (key, name, mark))| {
                let key = key.unwrap_or_else(|| {
                    if name.is_empty() {
                        index.into()
                    } else {
                        name.clone().into()
                    }
                });
                let n = counts.entry(key.clone()).or_insert(0usize);
                let key = if *n == 0 {
                    key
                } else {
                    (key, format!("duplicate-{n}")).into()
                };
                *n += 1;
                if settings.hidden_ids.as_ref().is_some_and(|set| set.contains(&key)) || saved.borrow().contains(&key) {
                    hidden.insert(index);
                }
                (key, name, mark)
            })
            .collect();
        if !shown {
            return Prepared { legend: None, hidden };
        }
        let mut legend = legend([], layout, cx);
        if let Some(height) = settings.height {
            legend.body = legend.body.h(height).overflow_hidden();
        }
        let view = window.current_view();
        for (index, (key, name, mark)) in entries.into_iter().enumerate() {
            let visible = !hidden.contains(&index);
            let item = if let Some(build) = &settings.item {
                let fill = match mark {
                    Swatch::Fill(fill) => fill,
                    Swatch::Target(color) | Swatch::VerticalTarget(color) => color.into(),
                };
                build(
                    &ChartLegendItem {
                        id: key.clone(),
                        index,
                        name: name.clone(),
                        fill,
                        visible,
                    },
                    window,
                    cx,
                )
            } else {
                mark.item(name.clone(), cx)
                    .opacity(if visible { 1. } else { 0.45 })
                    .into_any()
            };
            if let Some(id) = id.filter(|_| interactive) {
                let saved = saved.clone();
                let keyed = settings.toggle.clone();
                let button_id = (id.clone(), format!("legend-{key:?}"));
                let changed = settings.changed.clone();
                let toggle = Rc::new(move |next: &bool, window: &mut Window, cx: &mut App| {
                    if !controlled {
                        if *next {
                            saved.borrow_mut().remove(&key);
                        } else {
                            saved.borrow_mut().insert(key.clone());
                        }
                        cx.notify(view);
                    }
                    if let Some(listener) = &keyed {
                        listener(&key, *next, window, cx);
                    }
                    if let Some(changed) = &changed {
                        changed(&ChartLegendChange { index, visible: *next }, window, cx);
                    }
                });
                let mut button =
                    treen_base::checkbox(button_id, visible, false, Some(toggle)).accessibility_label(name);
                if button.focus_handle(window, cx).is_focused(window) && window.last_input_was_keyboard() {
                    button = button.bg(cx.theme().muted);
                }
                legend.body = legend.body.child(button.cursor_pointer().child(item));
            } else {
                legend.body = legend.body.child(item);
            }
        }
        Prepared {
            legend: Some(legend),
            hidden,
        }
    }
}

// Store palette positions, so changing theme colors does not invalidate series identity.
// Keep at most the previous frame's keys, even for a chart with a stream of new series.
pub(super) fn assign_colors<'a>(
    chart: &ElementId,
    series: impl IntoIterator<Item = (Option<&'a ElementId>, Option<&'a mut Option<ChartFill>>)>,
    window: &mut Window,
    cx: &App,
) {
    let colors = super::parts::palette_colors(cx);
    window.with_global_id((chart.clone(), "palette").into(), |id, w| {
        w.with_element_state(id, |old: Option<HashMap<ElementId, usize>>, _| {
            let mut slots = old.unwrap_or_default();
            let mut used = colors.map(|_| false);
            let mut pending = Vec::new();
            let mut retained = HashSet::new();
            for (i, (key, fill)) in series.into_iter().enumerate() {
                let Some(key) = key else {
                    used[i % colors.len()] = true;
                    continue;
                };
                retained.insert(key);
                let Some(fill) = fill.filter(|v| v.is_none()) else {
                    continue;
                };
                if let Some(&slot) = slots.get(key) {
                    used[slot] = true;
                    *fill = Some(colors[slot].into());
                } else {
                    pending.push((i, key, fill));
                }
            }
            slots.retain(|key, _| retained.contains(key));
            for (i, key, fill) in pending {
                let slot = (i..i + colors.len())
                    .map(|j| j % colors.len())
                    .find(|&j| !used[j])
                    .unwrap_or(i % colors.len());
                used[slot] = true;
                slots.insert(key.clone(), slot);
                *fill = Some(colors[slot].into());
            }
            ((), slots)
        })
    });
}
