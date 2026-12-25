//! Build desktop windows with GPUI layout and Treen components.
//!
//! Import [`prelude`] for common GPUI layouts and Treen extension traits.
//! Choose components from the crate root and access other GPUI APIs through [`gpui`].
//! Call [`application()`] to select the platform and [`init()`] for each window.
//!
//! ```no_run
//! use treen::{Button, IconName, prelude::*};
//!
//! struct Home;
//!
//! impl Render for Home {
//!     fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         div().flex().items_center().gap(cx.theme().space().s8)
//!             .child(text!("Project"))
//!             .child(Button::new("save").small().icon(IconName::Save).label("Save"))
//!     }
//! }
//!
//! fn main() {
//!     treen::application().run(|cx| {
//!         treen::set_locale("en", cx);
//!         cx.open_window(WindowOptions::default(), treen::init(|_, _| Home))
//!             .detach_and_log_err(cx);
//!     });
//! }
//! ```
//!
//! GPUI 0.3's `#[derive(IntoElement)]` and `actions!` expand to absolute
//! `::gpui` paths. When using these macros without a direct GPUI dependency,
//! put `extern crate self as gpui;` and `use treen::gpui::*;` at the crate root.
//!
//! Enable `embed` for application asset directories and `test-support` in
//! dev-dependencies for GPUI's headless test helpers.

pub use chrono;
pub use gpui;
pub use gpui_platform::{self as platform, application};
pub use rust_i18n;
pub use treen_base as base;
pub use treen_theme::{self as theme, apply as apply_theme};
pub use treen_ui::*;

/// Common GPUI view types, layout functions and Treen extension traits.
/// Import the components you use alongside this prelude.
pub mod prelude {
    pub use gpui::{AnyElement, App, Entity, SharedString, Window, WindowOptions, div, prelude::*, px, relative, text};
    pub use treen_theme::ActiveTheme;
    pub use treen_ui::{ButtonVariants, ScrollableElement, Sizable};
}
