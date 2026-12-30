//! One retained vector per animated column. Only a moving column needs a second
//! vector. Never create a GPUI state or a scheduled callback for each point.

use crate::ActiveTheme as _;
use gpui::*;
use std::{collections::HashMap, time::Instant};

#[derive(Default)]
struct Column {
    keys: Vec<ElementId>,
    target: Vec<f64>,
    from: Vec<f64>,
    started: Option<Instant>,
}

impl Column {
    fn at(&self, i: usize, t: f64) -> f64 {
        let to = self.target[i];
        match self.from.get(i) {
            Some(&from) if t < 1. && from.is_finite() && to.is_finite() => from * (1. - t) + to * t,
            _ => to,
        }
    }

    fn sample(&mut self, values: &mut [f64], keys: &[ElementId], now: Instant, cx: &App) -> bool {
        let motion = cx.theme().motion_tokens();
        let t = self.started.map_or(1., |start| {
            let elapsed = now.saturating_duration_since(start);
            if elapsed >= motion.duration_enter {
                1.
            } else {
                f64::from((motion.easing_out)(elapsed.div_duration_f32(motion.duration_enter)).clamp(0., 1.))
            }
        });
        let changed = self.keys != keys
            || self.target.len() != values.len()
            || self
                .target
                .iter()
                .zip(values.iter())
                .any(|(a, b)| a.to_bits() != b.to_bits());
        if changed {
            let mut from = Vec::with_capacity(values.len());
            if self.keys != keys && !keys.is_empty() {
                let old: HashMap<_, _> = self.keys.iter().enumerate().map(|(i, k)| (k, i)).collect();
                for (i, key) in keys.iter().enumerate() {
                    from.push(old.get(key).map_or(values[i], |&prev| self.at(prev, t)));
                }
            } else {
                for (i, &v) in values.iter().enumerate() {
                    from.push(if i < self.target.len() { self.at(i, t) } else { v });
                }
            }
            self.keys.clear();
            self.keys.extend_from_slice(keys);
            self.target.clear();
            self.target.extend_from_slice(values);
            if from
                .iter()
                .zip(values.iter())
                .any(|(&a, &b)| a.is_finite() && b.is_finite() && a != b)
            {
                self.from = from;
                self.started = Some(now);
            } else {
                self.started = None;
            }
        } else if t >= 1. {
            self.started = None;
        }
        if self.started.is_none() {
            self.from = Vec::new();
            return false;
        }
        for (i, value) in values.iter_mut().enumerate() {
            *value = self.at(i, if changed { 0. } else { t });
        }
        true
    }
}

pub(super) fn channel(group: &'static str, i: usize, key: Option<&ElementId>) -> ElementId {
    key.map_or_else(|| (group, i).into(), |id| (id.clone(), group).into())
}

pub(super) fn animate(
    id: &ElementId,
    channel: impl Into<ElementId>,
    values: &mut [f64],
    keys: &[ElementId],
    window: &mut Window,
    cx: &mut App,
) {
    if cx.reduce_motion() || cx.theme().motion_tokens().duration_enter.is_zero() || values.is_empty() {
        return;
    }
    let now = cx.background_executor().now();
    let moving = window.with_global_id(id.clone(), |_, window| {
        window.with_global_id(channel.into(), |id, window| {
            window.with_element_state(id, |previous: Option<Column>, _| {
                let Some(mut state) = previous else {
                    return (
                        false,
                        Column {
                            target: values.to_vec(),
                            keys: keys.to_vec(),
                            ..Default::default()
                        },
                    );
                };
                let moving = state.sample(values, keys, now, cx);
                (moving, state)
            })
        })
    });
    if moving {
        treen_base::motion::request_frame(window.current_view(), window, cx);
    }
}
