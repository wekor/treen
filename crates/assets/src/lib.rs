//! Built-in icons and optional GPUI asset sources for application directories.
//! Each [`IconName`] refers to one embedded SVG. Only catalog browsers need [`IconName::ALL`].
//!
//! ```
//! use treen_assets::IconName;
//!
//! let icon = IconName::Save;
//! assert_eq!(icon.path(), "icons/save.svg");
//! assert!(icon.svg().starts_with(b"<svg"));
//! ```

#![warn(missing_docs)]

mod icon;
#[cfg(feature = "embed")]
#[doc(hidden)]
pub mod source;

pub use icon::{IconName, IconNamed};

/// Lucide and Feather notices for the application's third-party licenses.
#[used]
pub static LUCIDE_LICENSE: &str = include_str!("../icons/LICENSE-LUCIDE");

#[cfg(test)]
mod tests;
