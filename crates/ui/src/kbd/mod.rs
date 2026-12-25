//! Keyboard shortcuts using the host's modifier names and symbols.

use gpui::*;
use unicode_segmentation::UnicodeSegmentation as _;

use crate::ActiveTheme as _;
use crate::style::badge_height;

/// One shortcut.
#[derive(IntoElement)]
#[must_use]
pub struct Kbd {
    id: ElementId,
    stroke: Keystroke,
}

impl Kbd {
    /// Identify a single shortcut by its call site. In a loop, give each keycap or row a stable ID.
    #[track_caller]
    pub fn new(stroke: Keystroke) -> Self {
        Self {
            id: std::panic::Location::caller().into(),
            stroke,
        }
    }

    /// Distinguish sibling shortcuts created at the same call site.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Format a shortcut for the native build target. Rendered keycaps follow GPUI's host OS.
    pub fn format(key: &Keystroke) -> String {
        let os = match std::env::consts::OS {
            "macos" => OperatingSystem::Mac,
            "windows" => OperatingSystem::Windows,
            "linux" => OperatingSystem::Linux,
            "freebsd" => OperatingSystem::FreeBsd,
            _ => OperatingSystem::Unknown,
        };
        Self::format_for(key, os)
    }

    /// Resolve the highest-priority binding in the target's context, including multi-stroke bindings.
    pub fn shortcut_for(action: &dyn Action, target: &FocusHandle, window: &Window, cx: &App) -> Option<SharedString> {
        let binding = window.highest_precedence_binding_for_action_in(action, target)?;
        Some(Self::format_binding(binding.keystrokes(), cx.platform_info().os).into())
    }

    /// Shortcut hints use 0.1 em tracking at 0.75 rem. Keep the original
    /// string on the menu item's accessibility node, including multi-key bindings.
    pub(crate) fn hint(label: &str) -> Div {
        let tracking = rems(0.075);
        div().flex_none().flex().text_xs().gap(tracking).pr(tracking).children(
            label
                .graphemes(true)
                .map(|g| Text::new_inaccessible(g.to_owned().into())),
        )
    }

    fn format_binding(strokes: &[KeybindingKeystroke], os: OperatingSystem) -> String {
        let mut label = String::new();
        for stroke in strokes {
            if !label.is_empty() {
                label.push(' ');
            }
            // A mapped Windows binding can display Ctrl+Shift+4 while matching Ctrl+$.
            Self::push_key(&mut label, stroke.modifiers(), stroke.key(), os);
        }
        label
    }

    pub(crate) fn format_for(key: &Keystroke, os: OperatingSystem) -> String {
        let mut label = String::new();
        Self::push_key(&mut label, &key.modifiers, &key.key, os);
        label
    }

    fn push_key(label: &mut String, m: &Modifiers, key: &str, os: OperatingSystem) {
        let named = |symbol, name| if os == OperatingSystem::Mac { symbol } else { name };
        let function = named("fn", "Fn");
        let control = named("⌃", "Ctrl");
        let alt = named("⌥", "Alt");
        let shift = named("⇧", "Shift");
        let platform = match os {
            OperatingSystem::Mac => "⌘",
            OperatingSystem::Windows => "Win",
            _ => "Super",
        };
        for (held, modifier) in [
            (m.function, function),
            (m.control, control),
            (m.alt, alt),
            (m.shift, shift),
            (m.platform, platform),
        ] {
            if held {
                label.push_str(modifier);
                if os != OperatingSystem::Mac {
                    label.push('+');
                }
            }
        }
        let name = match key {
            "function" | "fn" => function,
            "control" | "ctrl" => control,
            "alt" => alt,
            "shift" => shift,
            "platform" | "cmd" => platform,
            "space" => "Space",
            "backspace" => named("⌫", "Backspace"),
            "delete" => named("⌦", "Delete"),
            "escape" => named("⎋", "Esc"),
            "enter" => named("⏎", "Enter"),
            "pagedown" => "Page Down",
            "pageup" => "Page Up",
            "left" => named("←", "Left"),
            "right" => named("→", "Right"),
            "up" => named("↑", "Up"),
            "down" => named("↓", "Down"),
            other => {
                let mut chars = other.chars();
                if let Some(first) = chars.next() {
                    label.extend(first.to_uppercase());
                    label.push_str(chars.as_str());
                }
                return;
            }
        };
        label.push_str(name);
    }
}

impl RenderOnce for Kbd {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme();
        let label = Self::format_for(&self.stroke, cx.platform_info().os).into();
        let height = badge_height(window, t);
        let text = if window.is_a11y_active() {
            Text::new(self.id, label)
        } else {
            Text::new_inaccessible(label)
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .h(height)
            .min_w(height)
            .px(t.space().s4)
            .rounded(t.radius().r6)
            .bg(t.muted)
            .text_color(t.muted_foreground)
            .text_size(t.typography().small.text_size())
            .line_height(height)
            .font_weight(FontWeight::MEDIUM)
            .child(text)
    }
}

#[cfg(test)]
mod tests {
    use super::Kbd;
    use crate::tests::{accessibility_nodes, themed_app};
    use gpui::{
        Context, IntoElement, Keystroke, OperatingSystem, ParentElement, PlatformInfo, PlatformTarget, Render, Window,
        div,
    };

    #[test]
    fn keycaps_follow_the_host_after_accessibility_activates() {
        struct Keys;
        impl Render for Keys {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().children(["cmd-k", "ctrl-k"].map(|key| Kbd::new(Keystroke::parse(key).unwrap()).id(key)))
            }
        }
        for (os, platform, control) in [
            (OperatingSystem::Mac, "⌘K", "⌃K"),
            (OperatingSystem::Windows, "Win+K", "Ctrl+K"),
            (OperatingSystem::Linux, "Super+K", "Ctrl+K"),
        ] {
            let mut app = themed_app();
            app.set_platform_info(PlatformInfo {
                os,
                target: PlatformTarget::Web,
            });
            let (_, cx) = app.add_window_view(|_, _| Keys);
            cx.update(|w, cx| w.draw(cx).clear(cx));
            cx.simulate_accessibility_activation();
            cx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
                let nodes = accessibility_nodes(w);
                for key in [platform, control] {
                    assert!(
                        nodes
                            .values()
                            .any(|node| node["aria"]["role"] == "Label" && node["aria"]["value"] == key),
                        "{os:?} {key}"
                    );
                }
            });
        }
    }

    #[test]
    fn a_shortcut_is_spelled_as_the_system_does() {
        let k = |s: &'static str| {
            let Ok(key) = gpui::Keystroke::parse(s) else {
                panic!("not a keystroke: {s}")
            };
            Kbd::format(&key)
        };
        if cfg!(target_os = "macos") {
            assert_eq!(k("cmd-k"), "⌘K");
            assert_eq!(k("cmd-enter"), "⌘⏎");
            assert_eq!(k("cmd-ctrl-shift-alt-a"), "⌃⌥⇧⌘A");
        } else {
            assert_eq!(k("ctrl-k"), "Ctrl+K");
            assert_eq!(k("ctrl-enter"), "Ctrl+Enter");
        }
    }

    #[test]
    fn sequences_keep_function_modifiers_and_named_keys() {
        let strokes =
            ["fn-k", "ctrl-enter"].map(|key| gpui::KeybindingKeystroke::from_keystroke(Keystroke::parse(key).unwrap()));
        assert_eq!(Kbd::format_binding(&strokes, OperatingSystem::Mac), "fnK ⌃⏎");
        assert_eq!(
            Kbd::format_binding(&strokes, OperatingSystem::Windows),
            "Fn+K Ctrl+Enter"
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn mapped_bindings_display_the_physical_shortcut() {
        let stroke = gpui::KeybindingKeystroke::new(
            Keystroke::parse("ctrl-$").unwrap(),
            gpui::Modifiers::control_shift(),
            "4".into(),
        );
        assert_eq!(Kbd::format_binding(&[stroke], OperatingSystem::Windows), "Ctrl+Shift+4");
    }

    #[test]
    fn named_keys_and_modifiers_follow_the_platform() {
        use OperatingSystem::{Mac, Windows};
        for (key, mac, windows) in [
            ("backspace", "⌫", "Backspace"),
            ("delete", "⌦", "Delete"),
            ("fn-k", "fnK", "Fn+K"),
            ("fn-ctrl-left", "fn⌃←", "Fn+Ctrl+Left"),
            ("fn", "fn", "Fn"),
            ("ctrl", "⌃", "Ctrl"),
            ("cmd", "⌘", "Win"),
            ("ctrl-unknown", "⌃Unknown", "Ctrl+Unknown"),
            ("alt-中", "⌥中", "Alt+中"),
            ("shift-🙂", "⇧🙂", "Shift+🙂"),
            ("ctrl-ß", "⌃SS", "Ctrl+SS"),
        ] {
            let stroke = gpui::Keystroke::parse(key).unwrap();
            assert_eq!(Kbd::format_for(&stroke, Mac), mac, "{key}");
            assert_eq!(Kbd::format_for(&stroke, Windows), windows, "{key}");
        }
    }
}
