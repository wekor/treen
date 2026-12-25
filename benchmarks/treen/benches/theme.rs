//! Measure theme changes in one application without window drawing or disk I/O.

use gpui::TestAppContext;
use std::{hint::black_box, time::Instant};
use treen_theme::{self as theme, ActiveTheme as _, Theme};

const COLORS: &str = r##"{"mode":"dark","colors":{"primary":"#0079c0","brand":"#00c080"}}"##;
const TOKENS: &str = r##"{"mode":"dark","colors":{"primary":"#0079c0","brand":"#00c080"},
    "tokens":{"spacing":{"s12":14},"font":{"size":17}}}"##;

fn measure(label: &str, mut apply: impl FnMut()) {
    let mut samples = Vec::with_capacity(100);
    for i in 0..110 {
        let start = Instant::now();
        for _ in 0..100 {
            apply();
        }
        if i >= 10 {
            samples.push(start.elapsed() / 100);
        }
    }
    samples.sort_unstable();
    println!(
        "Theme {label} (per change) p50 {:?}, p95 {:?}",
        samples[49], samples[94]
    );
}

fn main() {
    let app = TestAppContext::single();
    app.update(theme::init);
    for (label, json) in [("colors", COLORS), ("tokens", TOKENS)] {
        measure(label, || app.update(|cx| theme::apply(black_box(json), cx).unwrap()));
        app.update(|cx| assert!(cx.theme().color("brand").is_some()));
    }
    let themes = [Theme::try_from("{}").unwrap(), Theme::try_from(COLORS).unwrap()];
    let mut current = 0;
    measure("prepared", || {
        current ^= 1;
        app.update(|cx| theme::apply(themes[current].clone(), cx).unwrap());
    });
    app.update(|cx| assert!(!cx.theme().is_dark()));
}
