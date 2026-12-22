//! GPUI adapter for application files. Built-in icons never use this source.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};
pub use rust_embed;

/// Register an application directory with GPUI, relative to the caller's Cargo.toml.
///
/// Enable the `embed` feature and pass `assets!("assets")` to `Application::with_assets`.
/// A file at `assets/images/logo.svg` is then available as `images/logo.svg`.
/// Debug builds read files from disk. Release builds include the entire directory,
/// so use a dedicated directory of public files without links to other directories.
///
/// To track additions in incremental release builds, print
/// `cargo::rerun-if-changed=assets` in the application's build script.
#[macro_export]
macro_rules! assets {
    ($folder:literal $(,)?) => {{
        // Resolve the derive's generated paths even if the caller renamed Treen.
        use $crate::source::rust_embed as __treen_embed;

        #[derive(__treen_embed::RustEmbed)]
        #[crate_path = "__treen_embed"]
        #[folder = $folder]
        struct Files;

        $crate::source::Directory(Files)
    }};
}

pub struct Directory<T>(pub T);

// Use the same relative, slash-separated keys on every platform and in both profiles.
fn valid_key(key: &str) -> bool {
    !key.contains(['\\', ':', '\0']) && key.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

impl<T: rust_embed::RustEmbed + Send + Sync + 'static> AssetSource for Directory<T> {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if !valid_key(path) {
            return Ok(None);
        }
        Ok(T::get(path).map(|file| file.data))
    }

    fn list(&self, prefix: &str) -> Result<Vec<SharedString>> {
        let mut paths: Vec<_> = T::iter()
            .filter(|path| path.starts_with(prefix) && valid_key(path))
            .map(SharedString::from)
            .collect();
        paths.sort_unstable();
        paths.dedup();
        Ok(paths)
    }
}
