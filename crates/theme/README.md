# treen-theme

Treen themes define colors, typography, spacing, control sizes, and motion preferences for GPUI apps. The host app chooses the theme and saves user preferences.

Apps that depend on [`treen`](https://github.com/wekor/treen) can import `treen::{prelude::*, theme::ThemeConfig}` to configure themes and read `cx.theme()`. The `resolve()` method returns `Result<Theme, ThemeError>`.

Both presets extend the [shadcn/ui Neutral palette](https://ui.shadcn.com/r/colors/neutral.json) to 38 built-in colors. Use the same `colors` object for overrides and application-specific names. Names are case-sensitive, and dots are part of the name.

```rust
use treen_theme::ThemeConfig;

let mut config = ThemeConfig::from_json(
    r##"{"colors":{"primary":"#1d4ed8","ball.run":"#15803d"}}"##,
).unwrap();
config.colors.insert("ball.idle", config.colors.muted);
let theme = config.resolve().unwrap();
assert_eq!(theme.color("primary"), Some(theme.primary));
assert!(theme.color("ball.run").is_some());
assert_eq!(theme.color("ball.idle"), Some(theme.muted));
assert_eq!(theme.color("ball.missing"), None);
```

Each status has a fill and a matching `-foreground` color for text and icons on that fill. Tints are derived from the fill in both presets and custom themes. Unrecognized names are available through `color(name)` and have no effect on built-in components.
