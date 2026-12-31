//! Application defaults and per-window integration for GPUI.

mod keyboard;
mod registration;

use gpui::*;

use crate::ActiveTheme as _;
pub(crate) use keyboard::traverse;
use keyboard::{CONTEXT, Traverse};
pub(crate) use registration::{registered_root, registration};

/// The GPUI handle returned when opening a window with [`init()`].
/// Use `handle.read(cx)?.content().clone()` to access the application's `Entity<V>`.
pub type WindowHandle<V> = gpui::WindowHandle<Root<V>>;

/// The window owns its content and renders overlays above it.
pub struct Root<V> {
    content: Entity<V>,
}

impl<V> Root<V> {
    /// Borrow the application's view without tying its lifetime to the window handle.
    pub fn content(&self) -> &Entity<V> {
        &self.content
    }
}

/// Build a GPUI window with Treen's theme, keyboard navigation and overlays.
///
/// Pass a view constructor such as `Home::new` to this function. GPUI runs the
/// returned builder when the window opens. It installs any missing application
/// defaults before constructing the view and preserves the host's theme and locale.
/// Host key bindings take priority over Treen defaults at the same context depth,
/// even when registered before the first window opens.
///
/// ```no_run
/// # use treen_ui as treen;
/// # use gpui::{App, Context, IntoElement, Render, TaskExt as _, Window, WindowOptions};
/// # struct Home;
/// # impl Home { fn new(_: &mut Window, _: &mut Context<Self>) -> Self { Self } }
/// # impl Render for Home {
/// #     fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { gpui::div() }
/// # }
/// # fn open(cx: &mut App) {
/// cx.open_window(WindowOptions::default(), treen::init(Home::new))
///     .detach_and_log_err(cx);
/// # }
/// ```
#[must_use = "pass this window builder to cx.open_window"]
pub fn init<V: Render + 'static>(
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) -> impl FnOnce(&mut Window, &mut App) -> Entity<Root<V>> + 'static {
    move |window, cx| {
        ensure_app(cx);
        // Constructors may resolve rem lengths before the root's first render.
        window.set_rem_size(cx.theme().font().size);
        cx.new(|cx| {
            registration::attach(window, cx);
            let content = cx.new(|cx| build(window, cx));
            Root { content }
        })
    }
}

fn ensure_theme(cx: &mut App) {
    if !cx.has_global::<treen_theme::Theme>() {
        treen_theme::init(cx);
    }
}

/// Prepare the theme's tabular digits in the background while GPUI opens a window.
///
/// Call once after applying the host theme and before opening a window that starts
/// with a number input. Without a theme this installs the default, just like
/// [`init`]. Other windows can leave font loading to GPUI.
pub fn prewarm_tabular_numbers(cx: &mut App) {
    ensure_theme(cx);
    let theme = cx.theme().font();
    let features = crate::style::tabular_numbers(theme.features.clone());
    if !features
        .tag_value_list()
        .iter()
        .any(|(tag, value)| tag == "tnum" && *value != 0)
    {
        return;
    }

    let mut digits = font(theme.family.clone());
    digits.weight = theme.body().weight;
    digits.features = features;
    let text_system = cx.text_system().clone();
    cx.background_spawn(async move { text_system.prewarm_fonts(&[digits]) })
        .detach();
}

pub(super) fn ensure_app(cx: &mut App) {
    ensure_theme(cx);
    keyboard::ensure_bindings(cx);
}

impl<V: Render + 'static> Render for Root<V> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hints = registration(window, cx)
            .map(|entry| entry.hints.clone())
            .and_then(|group| group.layer(window, cx, crate::tooltip::draw));
        window_surface(window, cx)
            .child(canvas(|_, _, _| (), |_, (), w, _| registration::track_presses(w)).absolute())
            .children(hints)
            .child(self.content.clone())
            .children(crate::modal_layers(window, cx))
            .children(crate::notification_list(window, cx))
            .children(crate::menu::context_menus(window, cx))
    }
}

/// Apply the same typography to transparent utility windows without painting a background.
pub fn transparent_surface(window: &mut Window, cx: &App) -> Div {
    let theme = cx.theme();
    let font = theme.font();
    let body = font.body();
    window.set_rem_size(font.size);
    div()
        .size_full()
        .font_family(font.family.clone())
        .font_features(font.features.clone())
        .text_size(body.text_size())
        .font_weight(body.weight)
        .line_height(relative(body.line_height))
        .text_color(theme.foreground)
}

/// Build the page surface each render so a theme change reaches the entire window.
/// Popups and dialogs handle traversal first through their more specific key contexts.
fn window_surface(window: &mut Window, cx: &App) -> Stateful<Div> {
    transparent_surface(window, cx)
        .id("treen-window")
        .relative()
        .bg(cx.theme().background)
        .key_context(CONTEXT)
        .on_action(Traverse::handle)
}

#[cfg(test)]
mod tests;
