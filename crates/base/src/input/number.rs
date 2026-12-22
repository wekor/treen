use super::*;

/// Direction shared by the step buttons, keyboard and assistive technology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spin {
    /// Add one step.
    Increase,
    /// Subtract one step.
    Decrease,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Number {
    pub step: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl Default for Number {
    fn default() -> Self {
        Self {
            step: 1.,
            min: None,
            max: None,
        }
    }
}

fn digits(text: &str) -> usize {
    text.split_once('.').map_or(0, |(_, fraction)| fraction.len())
}

impl Number {
    fn with_bounds(self, min: Option<f64>, max: Option<f64>) -> Self {
        if min.is_some_and(|n| !n.is_finite())
            || max.is_some_and(|n| !n.is_finite())
            || matches!((min, max), (Some(a), Some(b)) if a > b)
        {
            return self;
        }
        Self { min, max, ..self }
    }

    fn with_step(self, step: f64) -> Self {
        if step.is_finite() && step > 0. {
            Self { step, ..self }
        } else {
            self
        }
    }

    pub(super) fn parse(text: &str) -> Option<f64> {
        text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
    }

    pub(super) fn accepts(text: &str) -> bool {
        matches!(text, "" | "-" | "." | "-.")
            || (text
                .strip_prefix('-')
                .unwrap_or(text)
                .bytes()
                .all(|b| b.is_ascii_digit() || b == b'.')
                && Self::parse(text).is_some())
    }

    fn clamp(self, n: f64) -> f64 {
        n.max(self.min.unwrap_or(f64::NEG_INFINITY))
            .min(self.max.unwrap_or(f64::INFINITY))
    }

    pub(super) fn on_blur(self, text: &str) -> Option<String> {
        let n = Self::parse(text)?;
        let clamped = self.clamp(n);
        (n != clamped).then(|| clamped.to_string())
    }

    fn allowed(self, text: &str, direction: Spin) -> bool {
        let value = Self::parse(text);
        match direction {
            Spin::Increase => self.max.is_none_or(|max| value.is_none_or(|n| n < max)),
            Spin::Decrease => self.min.is_none_or(|min| value.is_some_and(|n| n > min)),
        }
    }

    pub(super) fn next(self, text: &str, direction: Spin) -> Option<String> {
        if !self.allowed(text, direction) {
            return None;
        }
        let current = Self::parse(text).unwrap_or_default();
        let delta = match direction {
            Spin::Increase => self.step,
            Spin::Decrease => -self.step,
        };
        let raw = current + delta;
        let n = self.clamp(raw);
        if !n.is_finite() {
            return None;
        }
        // Preserve typed trailing zeros and the step's decimal precision, including fractional limits.
        let mut precision = digits(text).max(digits(&self.step.to_string()));
        if raw != n {
            precision = precision.max(digits(&n.to_string()));
        }
        Some(format!("{n:.precision$}", precision = precision.min(324)))
    }
}

impl InputState {
    /// Parse the last committed text as a finite number, without clamping it.
    /// Empty or incomplete drafts return `None`. Use [Self::value] for the original text.
    pub fn numeric_value(&self) -> Option<f64> {
        Number::parse(self.buffer.committed())
    }

    /// A positive increment for a spin button.
    pub fn step(mut self, step: f64) -> Self {
        self.number = self.number.with_step(step);
        self
    }

    /// Inclusive lower bound, applied on stepping and blur.
    pub fn min(mut self, min: f64) -> Self {
        self.number = self.number.with_bounds(Some(min), self.number.max);
        self
    }

    /// Inclusive upper bound, applied on stepping and blur.
    pub fn max(mut self, max: f64) -> Self {
        self.number = self.number.with_bounds(self.number.min, Some(max));
        self
    }

    fn update_number(&mut self, number: Number, cx: &mut Context<Self>) {
        if self.number != number {
            self.number = number;
            cx.notify();
        }
    }

    /// Update the lower bound for stepping and blur without editing the draft.
    /// Pass `None` to clear it. Invalid bounds leave the previous limit in place.
    pub fn set_min(&mut self, min: Option<f64>, _: &mut Window, cx: &mut Context<Self>) {
        self.update_number(self.number.with_bounds(min, self.number.max), cx);
    }

    /// Update the upper bound for stepping and blur without editing the draft.
    /// Pass `None` to clear it. Invalid bounds leave the previous limit in place.
    pub fn set_max(&mut self, max: Option<f64>, _: &mut Window, cx: &mut Context<Self>) {
        self.update_number(self.number.with_bounds(self.number.min, max), cx);
    }

    /// Update the increment without editing the draft. Ignore nonpositive or nonfinite values.
    pub fn set_step(&mut self, step: f64, _: &mut Window, cx: &mut Context<Self>) {
        self.update_number(self.number.with_step(step), cx);
    }

    /// Whether a control can step in this direction.
    pub fn can_spin(&self, direction: Spin) -> bool {
        self.is_editable() && !self.is_composing() && self.number.allowed(self.buffer.committed(), direction)
    }
}

impl<const MULTI: bool> TextState<MULTI> {
    /// Change a mounted number field using the same validation and undo path as typing.
    pub fn spin(&mut self, direction: Spin, window: &mut Window, cx: &mut Context<Self>) {
        if self.numeric
            && self.is_editable()
            && !self.is_composing()
            && let Some(next) = self.number.next(self.buffer.committed(), direction)
        {
            self.replace(0..self.buffer.current.text.len(), &next, window, cx);
        }
    }
}
