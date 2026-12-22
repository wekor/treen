//! Theme documents override a preset. Hosts choose when to install the resolved result.

use std::{collections::BTreeMap, sync::LazyLock};

use gpui::Hsla;

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::{ColorConfig, Colors, Theme, Tokens};

/// A configuration rejected before it can be installed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ThemeError {
    /// The name is empty, padded or contains a control character.
    InvalidName,
    /// A token or a combination of tokens failed validation.
    InvalidTokens(String),
}

impl std::fmt::Display for ThemeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidName => f.write_str("invalid theme name"),
            Self::InvalidTokens(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ThemeError {}

/// Appearance selects both the base palette and the shades used for tinted controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeAppearance {
    /// Light surfaces with dark foregrounds.
    #[default]
    Light,
    /// Dark surfaces with light foregrounds.
    Dark,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Preset {
    name: String,
    mode: ThemeAppearance,
    colors: Colors,
    tokens: Option<Value>,
}

static LIGHT: LazyLock<Preset> =
    LazyLock::new(|| serde_json::from_str(include_str!("../default.json")).expect("invalid bundled light theme"));
static DARK: LazyLock<Preset> =
    LazyLock::new(|| serde_json::from_str(include_str!("../dark.json")).expect("invalid bundled dark theme"));

impl ThemeAppearance {
    fn preset(self) -> &'static Preset {
        let preset = match self {
            Self::Light => &*LIGHT,
            Self::Dark => &*DARK,
        };
        debug_assert_eq!(preset.mode, self);
        preset
    }

    pub(super) fn palette(self) -> &'static Colors {
        &self.preset().colors
    }
}

/// An editable theme. Read final, inherited colors from the resolved theme.
#[derive(Clone, Debug)]
pub struct ThemeConfig {
    /// Display name for the resolved theme.
    pub name: String,
    /// Preset used for colors without an explicit override.
    pub mode: ThemeAppearance,
    /// Built-in colors and any additional names defined by the host.
    pub colors: ColorConfig,
    /// Layout, typography and animation settings to validate during resolution.
    pub tokens: Tokens,
}

/// Omitted fields inherit. Only the colors object accepts arbitrary names.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Document {
    #[serde(deserialize_with = "theme_name")]
    name: Option<String>,
    mode: ThemeAppearance,
    colors: BTreeMap<String, Hsla>,
    tokens: Map<String, Value>,
}

fn theme_name<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    String::deserialize(deserializer).map(Some)
}

// Numeric scales are merged by step. A font feature set replaces the entire previous set.
fn merge_tokens(base: &mut Value, changes: Map<String, Value>) {
    for (key, value) in changes {
        match value {
            Value::Object(fields) if base[&key].is_object() && key != "features" => {
                merge_tokens(&mut base[&key], fields);
            }
            value => base[key] = value,
        }
    }
}

impl Document {
    fn into_config(self) -> Result<ThemeConfig, serde_json::Error> {
        let preset = self.mode.preset();
        let mut tokens = preset
            .tokens
            .as_ref()
            .or(LIGHT.tokens.as_ref())
            .expect("missing default tokens")
            .clone();
        merge_tokens(&mut tokens, self.tokens);
        Ok(ThemeConfig {
            name: self.name.unwrap_or_else(|| preset.name.clone()),
            mode: self.mode,
            colors: ColorConfig::new(self.mode, self.colors),
            tokens: serde_json::from_value(tokens)?,
        })
    }
}

impl<'de> Deserialize<'de> for ThemeConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Document::deserialize(deserializer)?
            .into_config()
            .map_err(serde::de::Error::custom)
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::for_mode(ThemeAppearance::Light)
    }
}

impl ThemeConfig {
    /// Start with the built-in theme for this appearance.
    pub fn for_mode(mode: ThemeAppearance) -> Self {
        Document {
            mode,
            ..Default::default()
        }
        .into_config()
        .expect("invalid bundled theme metrics")
    }

    /// Read a full theme or a partial override, without changing the active theme.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Validate the name and tokens and resolve platform fonts without modifying the app.
    pub fn resolve(mut self) -> Result<Theme, ThemeError> {
        if self.name.is_empty() || self.name.trim() != self.name || self.name.chars().any(char::is_control) {
            return Err(ThemeError::InvalidName);
        }
        self.tokens.validate().map_err(ThemeError::InvalidTokens)?;
        let colors = self.colors.resolve(self.mode);
        Ok(Theme {
            name: self.name.into(),
            appearance: self.mode,
            colors: crate::ResolvedColors::new(colors, self.mode).into(),
            tokens: self.tokens,
        })
    }
}
