//! Shared helpers for headless GPUI tests. Only compiled for tests or explicit test support.

use gpui::{KeyDownEvent, KeyUpEvent, Keystroke, VisualTestContext, Window};
use serde_json::{Map, Value};

/// Read the last drawn accessibility tree without scheduling another frame.
pub fn accessibility_nodes(window: &Window) -> Map<String, Value> {
    let json = window.debug_a11y_tree_json().expect("accessibility must be active");
    let mut tree: Value = serde_json::from_str(&json).unwrap();
    let Value::Object(nodes) = tree["nodes"].take() else {
        panic!("missing accessibility nodes in {json}");
    };
    nodes
}

/// Begin a keystroke so the test can change the view before release.
pub fn key_down(cx: &mut VisualTestContext, key: &'static str) -> Keystroke {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    keystroke
}

/// Deliver both halves of a keystroke and draw the resulting frame.
pub fn press(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = key_down(cx, key);
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.update(|w, cx| w.draw(cx).clear(cx));
}

#[cfg(test)]
pub(crate) fn supports_action(aria: &Value, action: &str) -> bool {
    aria["on_action"]
        .as_array()
        .is_some_and(|actions| actions.iter().any(|a| a == action))
}
