use std::fmt;
use std::hash::{Hash, Hasher};

use gpui::SharedString;

/// An icon supplied by a GPUI asset path or an embedded catalog entry.
/// Applications with an existing asset source only need to implement [`Self::path`].
pub trait IconNamed {
    /// Logical path passed to the host application's asset source.
    fn path(self) -> SharedString;

    /// Return the built-in glyph when the icon can render without a host asset source.
    fn embedded(&self) -> Option<IconName> {
        None
    }
}

impl IconNamed for IconName {
    fn path(self) -> SharedString {
        SharedString::new_static(IconName::path(self))
    }

    fn embedded(&self) -> Option<IconName> {
        Some(*self)
    }
}

/// A copyable reference to a single SVG. Each associated constant links independently.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct IconName(&'static Glyph);

#[derive(PartialEq, Eq)]
struct Glyph {
    name: &'static str,
    path: &'static str,
    cache_key: &'static str,
    svg: &'static [u8],
}

impl IconName {
    /// Rust identifier, such as `ArrowRight`.
    pub const fn name(self) -> &'static str {
        self.0.name
    }

    /// Stable logical path, such as `icons/arrow-right.svg`.
    pub const fn path(self) -> &'static str {
        self.0.path
    }

    /// Original bytes for rendering without a GPUI asset source.
    pub const fn svg(self) -> &'static [u8] {
        self.0.svg
    }

    /// A private atlas namespace keeps built-ins separate from paths supplied by the host.
    #[doc(hidden)]
    pub const fn cache_key(self) -> &'static str {
        self.0.cache_key
    }

    /// Resolve a logical path at runtime. This opts into the complete catalog.
    pub fn from_path(path: &str) -> Option<Self> {
        Self::ALL
            .binary_search_by_key(&path, |icon| icon.path())
            .ok()
            .map(|i| Self::ALL[i])
    }
}

impl fmt::Debug for IconName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Hash for IconName {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.path().hash(state);
    }
}

macro_rules! icons {
    ($($ident:ident => ($name:literal, $file:literal),)*) => {
        #[allow(non_upper_case_globals)]
        impl IconName {
            $(#[doc = concat!("Built-in icon at `icons/", $name, "`.")]
            pub const $ident: Self = {
                // A static gives every caller the same symbol, including callers in other crates.
                static GLYPH: Glyph = Glyph {
                    name: stringify!($ident),
                    path: concat!("icons/", $name),
                    cache_key: concat!("treen://", env!("CARGO_PKG_VERSION"), "/", $file),
                    svg: include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/icons/", $file)),
                };
                Self(&GLYPH)
            };)*

            /// The complete catalog, including aliases, sorted by logical path.
            pub const ALL: &'static [Self] = &[$(Self::$ident,)*];
        }
    }
}

include!(concat!(env!("OUT_DIR"), "/icons.rs"));
