//! Shared motion preferences and defaults for GPUI animations.

mod easing;
#[cfg(test)]
mod tests;

use std::time::Duration;

use gpui::{Pixels, SpringConfig, px};
use serde::{Deserialize, Deserializer};

fn milliseconds<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Duration, D::Error> {
    u32::deserialize(deserializer).map(|ms| Duration::from_millis(ms.into()))
}

/// Staggered surfaces fade in and rise into their layout positions.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EntranceMotion {
    /// Delay between consecutive surfaces. Zero starts them together.
    #[serde(rename = "stagger_ms", deserialize_with = "milliseconds")]
    pub stagger: Duration,
    /// Time for one surface to reach its final position and opacity.
    #[serde(rename = "duration_ms", deserialize_with = "milliseconds")]
    pub duration: Duration,
    /// Initial vertical offset in logical pixels. Zero keeps only the fade.
    pub distance: Pixels,
}

impl Default for EntranceMotion {
    fn default() -> Self {
        Self {
            stagger: Duration::from_millis(80),
            duration: Duration::from_millis(500),
            distance: px(18.),
        }
    }
}

/// Visibility and thumb expansion for overlay scrollbars.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScrollbarMotion {
    /// Fade in after scrolling starts.
    #[serde(rename = "show_ms", deserialize_with = "milliseconds")]
    pub show: Duration,
    /// Fade out after the idle period.
    #[serde(rename = "hide_ms", deserialize_with = "milliseconds")]
    pub hide: Duration,
    /// Grow or shrink the thumb when its active state changes.
    #[serde(rename = "expand_ms", deserialize_with = "milliseconds")]
    pub expand: Duration,
    /// Keep a scrolling indicator visible after the last offset change.
    #[serde(rename = "idle_ms", deserialize_with = "milliseconds")]
    pub idle: Duration,
}

impl Default for ScrollbarMotion {
    fn default() -> Self {
        Self {
            show: Duration::from_millis(300),
            hide: Duration::from_millis(500),
            expand: Duration::from_millis(300),
            idle: Duration::from_secs(2),
        }
    }
}

/// Duration of one complete cycle for each indeterminate loading effect.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LoadingMotion {
    /// One full rotation.
    #[serde(rename = "spinner_ms", deserialize_with = "milliseconds")]
    pub spinner: Duration,
    /// One pass across a loading bar.
    #[serde(rename = "progress_ms", deserialize_with = "milliseconds")]
    pub progress: Duration,
    /// One fade out and back in for all placeholders.
    #[serde(rename = "skeleton_ms", deserialize_with = "milliseconds")]
    pub skeleton: Duration,
}

impl Default for LoadingMotion {
    fn default() -> Self {
        Self {
            spinner: Duration::from_millis(800),
            progress: Duration::from_secs(1),
            skeleton: Duration::from_secs(2),
        }
    }
}

/// Shared timings for controls and larger moving surfaces.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Motion {
    /// Opening and closing a small popup.
    #[serde(rename = "popup_ms", deserialize_with = "milliseconds")]
    pub duration_popup: Duration,
    /// Fading content in or out.
    #[serde(rename = "fade_ms", deserialize_with = "milliseconds")]
    pub duration_fade: Duration,
    /// Changing the state of an individual control.
    #[serde(rename = "control_ms", deserialize_with = "milliseconds")]
    pub duration_control: Duration,
    /// Expanding or collapsing a panel.
    #[serde(rename = "panel_ms", deserialize_with = "milliseconds")]
    pub duration_panel: Duration,
    /// Standard movement between two positions.
    #[serde(rename = "normal_ms", deserialize_with = "milliseconds")]
    pub duration_normal: Duration,
    /// Longer entrance animations, such as newly inserted rows.
    #[serde(rename = "enter_ms", deserialize_with = "milliseconds")]
    pub duration_enter: Duration,
    /// Timings and displacement for groups of surfaces.
    pub entrance: EntranceMotion,
    /// Timings for overlay tracks and thumbs.
    pub scrollbar: ScrollbarMotion,
    /// Cycle lengths for loading indicators.
    pub loading: LoadingMotion,
    /// Map elapsed progress in the unit interval to eased movement progress.
    #[serde(skip)]
    pub easing_move: fn(f32) -> f32,
    /// Decelerate toggles and dialogs towards their target.
    #[serde(skip)]
    pub easing_out: fn(f32) -> f32,
    /// Standard CSS ease for entering and repositioning notifications.
    #[serde(skip)]
    pub easing_standard: fn(f32) -> f32,
    /// Briefly pass the target before settling, as for newly inserted rows.
    #[serde(skip)]
    pub easing_overshoot: fn(f32) -> f32,
    /// Spring parameters for movement that can change direction mid-animation.
    #[serde(skip)]
    pub spring_move: SpringConfig,
}

impl Motion {
    pub(crate) fn validate(&self) -> Result<(), String> {
        for (name, duration) in [
            ("popup_ms", self.duration_popup),
            ("fade_ms", self.duration_fade),
            ("control_ms", self.duration_control),
            ("panel_ms", self.duration_panel),
            ("normal_ms", self.duration_normal),
            ("enter_ms", self.duration_enter),
            ("entrance.duration_ms", self.entrance.duration),
            ("scrollbar.show_ms", self.scrollbar.show),
            ("scrollbar.hide_ms", self.scrollbar.hide),
            ("scrollbar.expand_ms", self.scrollbar.expand),
            ("scrollbar.idle_ms", self.scrollbar.idle),
            ("loading.spinner_ms", self.loading.spinner),
            ("loading.progress_ms", self.loading.progress),
            ("loading.skeleton_ms", self.loading.skeleton),
        ] {
            if duration.is_zero() {
                return Err(format!("motion.{name} must be positive"));
            }
        }
        let distance = f32::from(self.entrance.distance);
        if !distance.is_finite() || distance < 0. {
            return Err("motion.entrance.distance must be finite and non-negative".into());
        }
        Ok(())
    }
}

impl Default for Motion {
    fn default() -> Self {
        // A 280 ms natural period and a damping ratio of 0.85 at unit mass.
        let omega = std::f32::consts::TAU / 0.28;
        Self {
            duration_popup: Duration::from_millis(100),
            duration_fade: Duration::from_millis(150),
            duration_control: Duration::from_millis(180),
            duration_panel: Duration::from_millis(200),
            duration_normal: Duration::from_millis(260),
            duration_enter: Duration::from_millis(400),
            entrance: EntranceMotion::default(),
            scrollbar: ScrollbarMotion::default(),
            loading: LoadingMotion::default(),
            easing_move: easing::movement,
            easing_out: easing::cubic_out,
            easing_standard: easing::standard,
            easing_overshoot: easing::back_out,
            spring_move: SpringConfig::new(omega * omega, 2. * 0.85 * omega, 1.),
        }
    }
}
