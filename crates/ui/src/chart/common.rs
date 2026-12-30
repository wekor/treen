//! Shared status presentation and source-row mapping for all chart geometries.

use super::ChartActivation;
use crate::{ActiveTheme as _, tr};
use gpui::*;
use treen_base::chart::{ChartNavigation, ChartRoot, ChartSlot};

/// Optional built-in report states. Omit this option to retain the original empty plot.
#[derive(Clone, Debug, Default)]
pub enum ChartStatus {
    /// Show the plot when data is available, otherwise a localized empty message.
    #[default]
    Auto,
    /// Show the empty state even if previous data is still available.
    Empty,
    /// Show the shared loading skeleton.
    Loading,
    /// Show a host-provided error, or the translated default for an empty string.
    Error(SharedString),
}

type EditValue = Box<dyn Fn(usize, &mut super::ChartTooltipRow)>;
type Changed = Box<dyn Fn(&Option<ChartActivation>, &mut Window, &mut App)>;

#[derive(Default)]
pub(super) struct Options {
    pub(super) slot: Option<ChartSlot>,
    pub(super) timeline: Option<std::rc::Rc<Vec<(f64, usize)>>>,
    pub(super) total: Option<SharedString>,
    pub(super) status: Option<ChartStatus>,
    pub(super) animate: bool,
    pub(super) appear_key: Option<ElementId>,
    pub(super) selected: Option<Option<usize>>,
    pub(super) selected_id: Option<ElementId>,
    pub(super) mark: Option<Box<Mark>>,

    pub(super) changed: Option<Changed>,
    pub(super) tooltip_value: Option<EditValue>,
}

#[derive(Default)]
pub(super) struct Mark {
    pub(super) selected: Option<usize>,
    pub(super) id: Option<ElementId>,
    pub(super) series: Vec<Option<ElementId>>,
    pub(super) points: Option<std::rc::Rc<std::collections::HashMap<(usize, usize), ElementId>>>,
}
/// Keep unused callbacks and optional state off the hot path for table cells.
#[derive(Default)]
pub(super) struct Features(Option<Box<Options>>);

/// Keep table navigation flags inline even on charts without other options.
#[derive(Clone, Copy)]
pub(super) struct Interaction {
    pub(super) enabled: bool,
    pub(super) tab_stop: bool,
}

impl Interaction {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            tab_stop: true,
        }
    }
}

pub(super) struct Rows<'a> {
    pub(super) interaction: Interaction,
    pub(super) len: usize,
    pub(super) keys: &'a [ElementId],
    pub(super) labels: &'a [SharedString],
    pub(super) indices: &'a [usize],
}

impl Rows<'_> {
    fn source(&self, row: usize) -> usize {
        self.indices.get(row).copied().unwrap_or(row)
    }

    fn display(&self, index: usize) -> Option<usize> {
        if self.indices.is_empty() {
            (index < self.len).then_some(index)
        } else {
            self.indices.iter().position(|&source| source == index)
        }
    }
}

impl Features {
    pub(super) fn edit(&mut self) -> &mut Options {
        self.0.get_or_insert_with(Default::default)
    }

    pub(super) fn reserve(&mut self, id: &mut ElementId, interaction: Interaction, window: &mut Window, cx: &mut App) {
        let slot = ChartSlot::new(id.clone(), interaction.enabled, interaction.tab_stop, window, cx);
        id.clone_from(slot.id());
        let options = self.edit();
        if options.animate && (options.selected.flatten().is_some() || slot.is_inspecting(window, cx)) {
            options.animate = false;
        }
        options.slot = Some(slot);
    }

    pub(super) fn edit_value(&self, index: usize, row: &mut super::ChartTooltipRow) {
        if let Some(edit) = self.0.as_ref().and_then(|o| o.tooltip_value.as_ref()) {
            edit(index, row);
        }
    }

    pub(super) fn custom_values(&self) -> bool {
        self.0.as_ref().is_some_and(|o| o.tooltip_value.is_some())
    }

    pub(super) fn appear_key(&self) -> Option<&ElementId> {
        self.0.as_ref()?.appear_key.as_ref()
    }

    pub(super) fn selected_id(&self) -> Option<&ElementId> {
        self.0.as_ref()?.selected_id.as_ref()
    }

    pub(super) fn animated(&self) -> bool {
        self.0.as_ref().is_some_and(|options| options.animate)
    }

    pub(super) fn total(&self) -> Option<&SharedString> {
        self.0.as_ref()?.total.as_ref()
    }

    pub(super) fn live_keys(&self) -> bool {
        self.0.as_ref().is_some_and(|o| o.timeline.is_some())
    }
    pub(super) fn controlled(&self) -> bool {
        self.0.as_ref().is_some_and(|o| o.selected.is_some())
    }
    pub(super) fn selection(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|options| options.selected.is_some() || options.changed.is_some())
    }

    pub(super) fn placeholder(
        &self,
        id: Option<&ElementId>,
        empty: bool,
        style: &StyleRefinement,
        cx: &App,
    ) -> Option<AnyElement> {
        let state = self.0.as_ref()?.status.as_ref()?;
        let (label, role) = match state {
            ChartStatus::Auto if !empty => return None,
            ChartStatus::Auto | ChartStatus::Empty => (SharedString::from(tr("chart.empty")), Role::Status),
            ChartStatus::Loading => (tr("chart.loading").into(), Role::Status),
            ChartStatus::Error(text) => (
                if text.is_empty() {
                    tr("chart.error").into()
                } else {
                    text.clone()
                },
                Role::Alert,
            ),
        };
        let theme = cx.theme();
        let ink = if role == Role::Alert {
            theme.destructive
        } else {
            theme.muted_foreground
        };
        let mut root = super::parts::with_text_style(div(), theme.font().body())
            .w_full()
            .h(theme.metrics().chart_height)
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .gap(theme.space().s8)
            .overflow_hidden()
            .text_color(ink);
        root.style().refine(style);
        if matches!(state, ChartStatus::Loading) {
            root = root.child(crate::skeleton_bar(relative(0.6), px(8.)));
        }
        let root = root.child(label.clone());
        Some(match id {
            Some(id) => root
                .id((id.clone(), "chart-status"))
                .role(role)
                .aria_label(label)
                .into_any(),
            None => root.into_any(),
        })
    }

    pub(super) fn root(
        &mut self,
        identity: (ElementId, Option<SharedString>),
        axis: Axis,
        mut rows: Rows<'_>,
        window: &mut Window,
        cx: &mut App,
    ) -> ChartRoot {
        if !rows.interaction.enabled {
            rows.len = 0;
        }
        let controlled = self.0.as_ref().and_then(|o| o.selected);
        let selected = match self.0.as_ref().and_then(|o| o.selected_id.as_ref()) {
            Some(id) => rows.keys.iter().position(|key| key == id),
            None => controlled.flatten().and_then(|i| rows.display(i)),
        }
        .filter(|&i| i < rows.len);
        let mut slot = self
            .0
            .as_mut()
            .and_then(|o| o.slot.take())
            .unwrap_or_else(|| ChartSlot::new(identity.0, rows.len > 0, rows.interaction.tab_stop, window, cx));
        let timeline = self.0.as_ref().and_then(|o| o.timeline.as_ref());
        if let Some(timeline) = timeline {
            let rows = timeline.clone();
            slot.live_keys(move |i| rows.get(i).copied().map(super::plot::coordinate_id));
        }
        let key = super::parts::row_key(rows.labels, rows.keys);
        let mut chart = slot.root(
            identity.1,
            ChartNavigation {
                len: rows.len,
                axis,
                selected: controlled.map(|_| selected),
            },
            |i| match timeline {
                Some(rows) => rows.get(i).copied().map(super::plot::coordinate_id),
                None => key(i),
            },
            window,
            cx,
        );
        let mark = self.0.as_mut().and_then(|o| o.mark.take());
        let selected_series = mark.as_ref().and_then(|mark| match &mark.id {
            Some(id) => mark.series.iter().position(|s| s.as_ref() == Some(id)),
            None => mark.selected.filter(|&i| i < mark.series.len()),
        });
        if let Some(changed) = self.0.as_mut().and_then(|o| o.changed.take()) {
            let current = chart.active.map(|row| ChartActivation {
                index: rows.source(row),
                row_id: chart
                    .active_series
                    .and_then(|i| mark.as_ref()?.points.as_ref()?.get(&(row, i)).cloned())
                    .or_else(|| rows.keys.get(row).cloned()),
                series: chart.active_series,
                series_id: chart.active_series.and_then(|i| mark.as_ref()?.series.get(i)?.clone()),
            });
            let id = Element::id(&chart.root).expect("chart roots are keyed");
            let notify = window.with_global_id((id, "selection").into(), |id, window| {
                if controlled.is_some() {
                    // A host update is not itself an input event.
                    let proposal = chart.active.map(|i| (i, chart.active_series));
                    window.with_element_state(id, |last: Option<Option<(usize, Option<usize>)>>, _| {
                        (
                            last.is_some_and(|prev| prev != proposal),
                            selected.map(|i| (i, selected_series)),
                        )
                    })
                } else {
                    window.with_element_state(id, |last: Option<Option<ChartActivation>>, _| {
                        (last.unwrap_or_default() != current, current.clone())
                    })
                }
            });
            if notify {
                window.defer(cx, move |window, cx| changed(&current, window, cx));
            }
        }
        if controlled.is_some() {
            chart.active = selected;
            chart.active_series = selected.and(selected_series);
            if chart.cursor.read(cx).series() != chart.active_series {
                chart
                    .cursor
                    .update(cx, |state, _| state.set_series(chart.active_series));
            }
        }
        chart
    }
}
