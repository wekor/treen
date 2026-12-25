//! Theme documents override a preset. Hosts choose when to install the resolved result.

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, LazyLock},
};

use gpui::Hsla;

use serde::de::{MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::{ColorConfig, Colors, ResolvedColors, ResolvedTheme, Theme, Tokens};

/// A configuration rejected before it can be installed.
#[derive(Debug)]
#[non_exhaustive]
pub enum ThemeError {
    /// A path was supplied and the file could not be read, parsed or validated.
    File {
        /// Path provided by the caller.
        path: PathBuf,
        /// The underlying read, parse or validation error.
        source: Box<ThemeError>,
    },
    /// The caller's theme file could not be read.
    ReadFile(std::io::Error),
    /// The input is malformed or does not match the theme document format.
    InvalidJson(serde_json::Error),
    /// The name is empty, padded or contains a control character.
    InvalidName,
    /// A token or a combination of tokens failed validation.
    InvalidTokens(String),
}

impl std::fmt::Display for ThemeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File { path, source } => write!(f, "{}: {source}", path.display()),
            Self::ReadFile(error) => write!(f, "could not read theme file: {error}"),
            Self::InvalidJson(error) => write!(f, "invalid theme JSON: {error}"),
            Self::InvalidName => f.write_str("invalid theme name"),
            Self::InvalidTokens(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ThemeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::File { source, .. } => Some(source.as_ref()),
            Self::ReadFile(error) => Some(error),
            Self::InvalidJson(error) => Some(error),
            Self::InvalidName | Self::InvalidTokens(_) => None,
        }
    }
}

impl From<serde_json::Error> for ThemeError {
    fn from(error: serde_json::Error) -> Self {
        Self::InvalidJson(error)
    }
}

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
    tokens: Option<PresetTokens>,
}

// The preset's LazyLock parses the defaults once. Only partial overrides need
// the JSON tree to merge nested fields before deserializing.
struct PresetTokens {
    defaults: Tokens,
    json: Value,
}

impl<'de> Deserialize<'de> for PresetTokens {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let json = Value::deserialize(deserializer)?;
        let defaults = Tokens::deserialize(&json).map_err(serde::de::Error::custom)?;
        Ok(Self { defaults, json })
    }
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

/// An editable theme. Pass it to [`crate::apply`] after making changes in Rust.
/// Read final, inherited colors from the resolved theme.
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
        let base = preset
            .tokens
            .as_ref()
            .or_else(|| LIGHT.tokens.as_ref())
            .expect("missing default tokens");
        let tokens = if self.tokens.is_empty() {
            base.defaults.clone()
        } else {
            let mut json = base.json.clone();
            merge_tokens(&mut json, self.tokens);
            serde_json::from_value(json)?
        };
        Ok(ThemeConfig {
            name: self.name.unwrap_or_else(|| preset.name.clone()),
            mode: self.mode,
            colors: ColorConfig::new(self.mode, self.colors),
            tokens,
        })
    }
}

// Serde also accepts positional arrays for structs. An empty array must not
// silently replace the current theme with all the preset defaults.
struct ThemeVisitor;

impl<'de> Visitor<'de> for ThemeVisitor {
    type Value = ThemeConfig;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a theme object")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        Document::deserialize(MapAccessDeserializer::new(map))?
            .into_config()
            .map_err(serde::de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for ThemeConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(ThemeVisitor)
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
        Ok(Theme(Arc::new(ResolvedTheme {
            name: self.name,
            appearance: self.mode,
            colors: ResolvedColors::new(colors, self.mode),
            icon: self.tokens.icon.to_rems(),
            tokens: self.tokens,
        })))
    }
}
