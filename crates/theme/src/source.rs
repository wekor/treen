//! Convert inputs without touching the GPUI application until validation succeeds.

use std::{
    convert::Infallible,
    fs::{self, File},
    path::{Path, PathBuf},
};

use gpui::App;
use serde::Deserialize;
use serde_json::Value;

use crate::{Theme, ThemeConfig, ThemeError};

/// Set the application's theme and refresh all open windows.
///
/// Pass a [`Path`], [`PathBuf`] or open [`File`] to read a file synchronously.
/// Strings always contain JSON, including content embedded with [`include_str!`].
/// A parsed [`serde_json::Value`], [`ThemeConfig`] or prepared [`Theme`] also works.
///
/// # Errors
///
/// A file, JSON or validation error leaves the active theme unchanged.
/// For path inputs, [`ThemeError::File`] retains the path and underlying error.
///
/// ```no_run
/// use std::path::Path;
/// use treen_theme::{self as theme, ThemeError};
///
/// fn select_theme(cx: &mut gpui::App) -> Result<(), ThemeError> {
///     theme::apply(Path::new("themes/ocean.json"), cx)
/// }
/// ```
pub fn apply(source: impl TryInto<Theme, Error: Into<ThemeError>>, cx: &mut App) -> Result<(), ThemeError> {
    let theme = source.try_into().map_err(Into::into)?;
    theme.install(cx);
    Ok(())
}

// An already resolved Theme converts to itself without an error.
impl From<Infallible> for ThemeError {
    fn from(never: Infallible) -> Self {
        match never {}
    }
}

impl TryFrom<ThemeConfig> for Theme {
    type Error = ThemeError;

    fn try_from(config: ThemeConfig) -> Result<Self, Self::Error> {
        config.resolve()
    }
}

impl TryFrom<&str> for Theme {
    type Error = ThemeError;

    fn try_from(json: &str) -> Result<Self, Self::Error> {
        ThemeConfig::from_json(json)?.resolve()
    }
}

impl TryFrom<&Value> for Theme {
    type Error = ThemeError;

    fn try_from(json: &Value) -> Result<Self, Self::Error> {
        ThemeConfig::deserialize(json)?.resolve()
    }
}

impl TryFrom<Value> for Theme {
    type Error = ThemeError;

    fn try_from(json: Value) -> Result<Self, Self::Error> {
        serde_json::from_value::<ThemeConfig>(json)?.resolve()
    }
}

impl TryFrom<&Path> for Theme {
    type Error = ThemeError;

    fn try_from(path: &Path) -> Result<Self, Self::Error> {
        fs::read_to_string(path)
            .map_err(ThemeError::ReadFile)
            .and_then(Self::try_from)
            .map_err(|source| ThemeError::File {
                path: path.to_owned(),
                source: Box::new(source),
            })
    }
}

impl TryFrom<File> for Theme {
    type Error = ThemeError;

    fn try_from(file: File) -> Result<Self, Self::Error> {
        Self::try_from(std::io::read_to_string(file).map_err(ThemeError::ReadFile)?)
    }
}

// Generic arguments do not get String -> str or PathBuf -> Path deref coercions.
macro_rules! via_borrow {
    ($method:ident, $($ty:ty),+) => {$(
        impl TryFrom<$ty> for Theme {
            type Error = ThemeError;

            fn try_from(source: $ty) -> Result<Self, Self::Error> {
                Self::try_from(source.$method())
            }
        }
    )*};
}

via_borrow!(as_str, String, &String);
via_borrow!(as_path, PathBuf, &PathBuf);
