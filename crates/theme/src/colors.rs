//! Resolve the built-in semantic colors and their theme overrides.

use std::{
    collections::BTreeMap,
    ops::{Deref, DerefMut},
};

use gpui::Hsla;
use serde::Deserialize;

use crate::ThemeAppearance;

// Each preset defines every color. Sparse edits inherit from the preset unless
// a source changes, in which case the dependent color follows that source.
// The declaration order makes cycles and references to unknown roles impossible.
macro_rules! colors {
    ($($field:ident: $key:literal $(for $($source:ident)|+ = $fallback:expr)?,)*) => {
        /// The complete semantic palette. Each field documents its JSON key.
        #[derive(Clone, Debug, PartialEq, Deserialize)]
        pub struct Colors {
            $(#[doc = $key] #[serde(rename = $key)] pub $field: Hsla,)*
            #[serde(flatten)]
            named: BTreeMap<String, Hsla>,
        }

        impl Colors {
            /// Look up a built-in or application color by its exact JSON name.
            /// Dots are ordinary characters. An undefined name returns `None`.
            pub fn color(&self, name: &str) -> Option<Hsla> {
                match name {
                    $($key => Some(self.$field),)*
                    _ => self.named.get(name).copied(),
                }
            }
        }

        #[derive(Clone, Debug)]
        struct Overrides {
            $($field: Option<Hsla>,)*
        }

        impl From<Colors> for ColorConfig {
            fn from(values: Colors) -> Self {
                let overrides = Overrides { $($field: Some(values.$field),)* };
                Self { values, overrides, mode: ThemeAppearance::Light, edited: false }
            }
        }

        impl ColorConfig {
            pub(super) fn new(mode: ThemeAppearance, mut colors: BTreeMap<String, Hsla>) -> Self {
                let overrides = Overrides { $($field: colors.remove($key),)* };
                let values = overrides.resolve(mode, colors);
                Self { values, mode, overrides, edited: false }
            }

            /// Set a built-in or application color by its exact JSON name.
            /// Explicit colors stay fixed when the appearance changes.
            pub fn insert(&mut self, name: impl AsRef<str>, color: Hsla) {
                let name = name.as_ref();
                match name {
                    $($key => {
                        self.capture_edits();
                        self.overrides.$field = Some(color);
                    },)*
                    _ => {
                        self.values.named.insert(name.to_owned(), color);
                        return;
                    }
                }
                self.values = self.overrides.resolve(self.mode, std::mem::take(&mut self.values.named));
            }
        }

        impl Overrides {
            fn resolve(&self, mode: ThemeAppearance, named: BTreeMap<String, Hsla>) -> Colors {
                let preset = mode.palette();
                $(let $field = match self.$field {
                    Some(color) => color,
                    $(None if $($source != preset.$source)||+ => $fallback,)?
                    None => preset.$field,
                };)*
                Colors { $($field,)* named }
            }

            fn apply_edits(&mut self, initial: &Colors, edited: &Colors) {
                $(if initial.$field != edited.$field { self.$field = Some(edited.$field); })*
            }
        }
    };
}

colors! {
    background: "background",
    foreground: "foreground" for background = on_fill(background),
    card: "card" for background = background,
    card_foreground: "card-foreground" for card | foreground = readable(foreground, background.blend(card)),
    popover: "popover" for background = background,
    popover_foreground: "popover-foreground" for popover | foreground = readable(foreground, background.blend(popover)),
    primary: "primary",
    primary_foreground: "primary-foreground" for primary = on_fill(background.blend(primary)),
    secondary: "secondary",
    secondary_foreground: "secondary-foreground" for secondary | foreground = readable(foreground, background.blend(secondary)),
    muted: "muted",
    muted_foreground: "muted-foreground" for muted = readable(foreground, background.blend(muted)),
    accent: "accent",
    accent_foreground: "accent-foreground" for accent | foreground = readable(foreground, background.blend(accent)),
    destructive: "destructive",
    destructive_foreground: "destructive-foreground" for destructive = on_fill(background.blend(destructive)),
    success: "success",
    success_foreground: "success-foreground" for success = on_fill(background.blend(success)),
    warning: "warning",
    warning_foreground: "warning-foreground" for warning = on_fill(background.blend(warning)),
    info: "info",
    info_foreground: "info-foreground" for info = on_fill(background.blend(info)),
    border: "border",
    input: "input",
    ring: "ring",
    text_selection: "text-selection",
    chart_1: "chart-1",
    chart_2: "chart-2",
    chart_3: "chart-3",
    chart_4: "chart-4",
    chart_5: "chart-5",
    sidebar: "sidebar",
    sidebar_foreground: "sidebar-foreground" for sidebar | foreground = readable(foreground, background.blend(sidebar)),
    sidebar_primary: "sidebar-primary" for primary = primary,
    sidebar_primary_foreground: "sidebar-primary-foreground" for sidebar_primary | primary_foreground =
        if sidebar_primary == primary { primary_foreground } else { on_fill(sidebar.blend(sidebar_primary)) },
    sidebar_accent: "sidebar-accent" for accent = accent,
    sidebar_accent_foreground: "sidebar-accent-foreground" for sidebar_accent | accent_foreground =
        if sidebar_accent == accent { accent_foreground } else { readable(sidebar_foreground, sidebar.blend(sidebar_accent)) },
    sidebar_border: "sidebar-border" for border = border,
    sidebar_ring: "sidebar-ring" for ring = ring,
}

fn luminance(color: Hsla) -> f32 {
    fn linear(value: f32) -> f32 {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    let c = color.to_rgb();
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

fn on_fill(color: Hsla) -> Hsla {
    if luminance(color) + 0.05 > (1.05_f32 * 0.05).sqrt() {
        Hsla::black()
    } else {
        Hsla::white()
    }
}

// Prefer the original hue for text on tinted surfaces. Move toward black
// or white only as far as necessary for ordinary text contrast.
pub(super) fn readable(ink: Hsla, surface: Hsla) -> Hsla {
    let base = luminance(surface) + 0.05;
    let enough = |color| {
        let y = luminance(surface.blend(color)) + 0.05;
        y.max(base) >= 4.5 * y.min(base)
    };
    if enough(ink) {
        return ink;
    }
    let mut result = on_fill(surface);
    let mut low = 0.;
    let mut high = 1.;
    let target = result.l;
    for _ in 0..8 {
        let fraction = (low + high) / 2.;
        let mut next = ink;
        next.l += (target - ink.l) * fraction;
        next.a += (1. - ink.a) * fraction;
        if enough(next) {
            result = next;
            high = fraction;
        } else {
            low = fraction;
        }
    }
    result
}

/// Editable colors, including the source of inherited values. JSON overrides stay explicit
/// even if a new theme uses the same value as the previous preset.
#[derive(Clone, Debug)]
pub struct ColorConfig {
    values: Colors,
    mode: ThemeAppearance,
    overrides: Overrides,
    // Only a mutable borrow can change fields without updating overrides.
    edited: bool,
}

impl ColorConfig {
    // Capture direct field edits before rebasing inherited colors on new values.
    fn capture_edits(&mut self) {
        if !self.edited {
            return;
        }
        let initial = self.overrides.resolve(self.mode, BTreeMap::new());
        self.overrides.apply_edits(&initial, &self.values);
        self.edited = false;
    }

    pub(super) fn resolve(mut self, mode: ThemeAppearance) -> Colors {
        let mut colors = if self.edited || self.mode != mode {
            self.capture_edits();
            self.overrides.resolve(mode, self.values.named)
        } else {
            self.values
        };
        // A translucent hover fill sits on the sidebar. Derive its ink once,
        // leaving the accent pair as the fallback when neither key is set.
        if let Some(hover) = colors.color("sidebar-hover") {
            colors
                .named
                .entry("sidebar-hover-foreground".into())
                .or_insert_with(|| on_fill(colors.background.blend(colors.sidebar).blend(hover)));
        }
        colors
    }
}

impl Deref for ColorConfig {
    type Target = Colors;

    fn deref(&self) -> &Colors {
        &self.values
    }
}

impl DerefMut for ColorConfig {
    fn deref_mut(&mut self) -> &mut Colors {
        self.edited = true;
        &mut self.values
    }
}
