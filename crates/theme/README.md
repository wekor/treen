# treen-theme

Treen themes define colors, typography, spacing, control sizes, and motion preferences for GPUI apps. The host app chooses the theme and saves user preferences.

Apps that depend on [`treen`](https://github.com/wekor/treen) can call `treen::theme::apply(source, cx)?` with a path, JSON text, a JSON object, or an editable `ThemeConfig`. Use `cx.theme()` to borrow the active theme. The `resolve()` method prepares a read-only `Theme` that you can clone and apply later.

Both presets extend the [shadcn/ui Neutral palette](https://ui.shadcn.com/r/colors/neutral.json) to 39 built-in colors.
Set `colors.text-selection` to customize the highlight behind selected text in read-only blocks and text fields. Both presets use translucent blue and preserve the text color.

Both presets use the font's default OpenType features for ordinary text, tables and tab counts.
Number inputs use tabular digits when the inherited feature set is empty. An explicit feature set takes priority.
Set `"features": {"tnum": 1}` under `tokens.font` for tabular digits throughout the window, or use
`"features": {"tnum": 0}` to disable them.

Use the same `colors` object for overrides and application-specific names. Names are case-sensitive, and dots are part of the name.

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

## Chart dimensions and colors

The chart defaults in `tokens.metrics` apply to both presets. Lengths are in logical pixels.
Use `chart_height` (240), `chart_bar_max_width` (48), `chart_bar_radius` (4), `chart_line_width` (2)
and `chart_legend_swatch` (8) for dimensions. The fraction `chart_bar_ratio` (0.7) sets the width
of a bar group within its category. The fill below an area series uses `chart_area_opacity` (0.4).
A chart can override the height, maximum bar width and radius individually.

Both presets use the [shadcn/ui Blue chart palette](https://github.com/shadcn-ui/ui/blob/7d685c2bd1f478c9227ccf762c5724d98d15bbcd/apps/v4/app/legacy-themes.css#L1-L8). The keys `chart-1` through `chart-5` correspond to Blue 300, 500, 600, 700 and 800. Charts cycle through these colors in order.

To make the second series teal and keep the other four shades of blue, set just `chart-2` in your theme JSON.

```json
{
  "colors": {
    "chart-2": "#0a9384"
  }
}
```

Omitting `mode` selects the light preset. Set `"mode": "dark"` at the top level to inherit the dark preset.

## Spacing

`tokens.spacing` has ten steps. JSON keys and Rust fields share the same names. The number is the default size in logical pixels for both presets.

| Name | `s2` | `s4` | `s6` | `s8` | `s10` | `s12` | `s16` | `s20` | `s24` | `s32` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Default | 2 | 4 | 6 | 8 | 10 | 12 | 16 | 20 | 24 | 32 |

Set `{"tokens":{"spacing":{"s6":7}}}` to change the gap between the icon and label in a regular button to 7 px. Read the customized value with `cx.theme().space().s6`. Other steps keep their defaults.

## Corner radii

`tokens.radius` has seven steps. Each number is the default radius in logical pixels. Radius and spacing can be set independently, even when they have the same default value.

| Name | `r6` | `r8` | `r10` | `r14` | `r18` | `r22` | `r26` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Default | 6 | 8 | 10 | 14 | 18 | 22 | 26 |

Notification cards use `cx.theme().radius().r18`. Set `{"tokens":{"radius":{"r18":20}}}` to give them a 20 px radius.

## Icon sizes

`tokens.icon` gives each icon size in logical pixels at a 16 px window rem. Both presets share the same defaults.

| Name | `i12` | `i14` | `i16` | `i20` | `i24` |
| --- | --- | --- | --- | --- | --- |
| Default | 12 | 14 | 16 | 20 | 24 |

Set `{"tokens":{"icon":{"i16":18}}}` in JSON or `config.tokens.icon.i16 = px(18.);` in Rust. Each size must be finite and positive. Omitted steps keep their defaults.

`cx.theme().icon().i16` returns a GPUI `Rems` value. With the override above, the icon measures 18 px at a 16 px window rem and 27 px at a 24 px window rem. Use `Icon::new(IconName::Search).size(cx.theme().icon().i16)` to follow the theme.
