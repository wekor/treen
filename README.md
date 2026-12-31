# Treen

Treen is a Rust desktop component library built on GPUI 0.3.0. Its default styles follow [shadcn/ui](https://ui.shadcn.com/). One dependency provides native GPUI layouts, components, themes, and icons.

[Run the Gallery](#run-the-gallery) · [Try the examples](#runnable-examples) · [Explore the source](#project-layout) · [Run benchmarks](benchmarks/README.md)

## Quick start

Use Rust 1.100 or later. Add `treen` to your app.

```sh
cargo add treen
```

Save this example as `src/main.rs` and run `cargo run`. A GPUI `div()` places a label and a Treen button in a row. Click **Show notification** to display a message.

```rust
use treen::{Button, IconName, Notification, prelude::*, push_notification};

struct Home;

impl Home {
    fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for Home {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap_3()
            .child(text!("Treen"))
            .child(
                Button::new("notify")
                    .icon(IconName::Bell)
                    .label("Show notification")
                    .on_click(|_, window, cx| push_notification(window, Notification::info("Hello from Treen"), cx)),
            )
    }
}

fn main() {
    treen::application().run(|cx| {
        treen::set_locale("en", cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        cx.open_window(WindowOptions::default(), treen::init(Home::new))
            .detach_and_log_err(cx);
    });
}
```

Pass `treen::init(Home::new)` to `cx.open_window` once per window. Treen sets up the shared theme and key bindings before constructing `Home`. Each window manages its own focus, dialogs, notifications, and context menus.

- GPUI loads fonts on demand. To overlap font loading with window creation, the [Gallery](examples/gallery/src/main.rs) prepares the initial page's font in the background after applying the theme and before `cx.open_window`. For a first screen with a number input, you can call `treen::prewarm_tabular_numbers(cx)` at that point. Tables and tab counts inherit your font features.
- Import components by name. In `use treen::{Button, prelude::*};`, the prelude provides `Render`, `div()`, and the traits for `.secondary()`, `.small()`, and `cx.theme()`. See the [complete example](src/lib.rs).
- Import additional native types from `treen::gpui`. If you use `#[derive(IntoElement)]` or `actions!` without a direct GPUI dependency, add `extern crate self as gpui;` and `use treen::gpui::*;` at the crate root. See [GPUI macros](docs/api-design.md#gpui-%E5%AE%8F).
- Call `treen::set_locale("en", cx)` to update the process-wide locale and refresh all windows in the app.
- You can register shortcuts before opening a window. At the same context depth, the app can override or disable component shortcuts. See [how to disable Tab](docs/api-design.md#%E5%BF%AB%E6%8D%B7%E9%94%AE%E4%BC%98%E5%85%88%E7%BA%A7).
- To pass more arguments to the view constructor, use a closure as in the [Gallery entry point](examples/gallery/src/main.rs). The [integration guide (in Chinese)](docs/api-design.md) covers window handles, component callbacks, and migration from an existing GPUI app.

Cargo resolves the component, interaction, theme, and icon crates automatically. To build from source, replace the dependency with one of these entries.

| Source | Entry under `[dependencies]` |
| --- | --- |
| Latest `main` | `treen = { git = "https://github.com/wekor/treen.git" }` |
| Local checkout next to your app | `treen = { path = "../treen" }` |

## Run the Gallery

Start the Gallery from the repository root.

```sh
cargo run --locked
```

The Gallery opens in Chinese. Select **EN** in the upper-right corner to switch to English. Some examples use Chinese labels and sample data.

On **All components**, search by English or Chinese name. You can also open a page directly.

```sh
cargo run --locked -p treen-gallery -- Button
cargo run --locked -p treen-gallery -- "Button Group"
cargo run --locked -p treen-gallery -- Icon
cargo run --locked -p treen-gallery -- Image
cargo run --locked -p treen-gallery -- Sidebar
cargo run --locked -p treen-gallery -- "Number Input"
cargo run --locked -p treen-gallery -- Questionnaire
cargo run --locked -p treen-gallery -- "Dropdown Menu"
cargo run --locked -p treen-gallery -- "Context Menu"
```

Each page shows the component on its own first, followed by basic usage and variants. Scroll down for combined controls and complete workflows. Each section has its own **Preview** and **Code** tabs and a button to copy the Rust snippet.

On the Button page, choose a button under **Variants** or **Sizes**, then switch to **Code** to see how to build it. **Success**, **Warning**, and **Destructive** each show default, solid, and outlined buttons. In **Review**, try **Approve** and **Send back**.

On the [Button Group page](examples/gallery/src/pages/button_group.rs), use the vertical buttons to adjust zoom or press the percentage to reset it. The split button copies a link, and its menu offers Markdown and HTML.

On the [Questionnaire page](examples/gallery/src/pages/questionnaire.rs), press A, B, or C to select an answer, then Enter to continue. Try typing a suggestion, skipping the optional question, or going back to edit an answer. The validation example requires at least two selections and uses number shortcuts.

Check question definitions with `let state = QuestionnaireState::new(items, cx)?;`, then create the GPUI entity with `cx.new(|_| state)`. Question names must be unique, and choice values must be unique within each question. A required question needs an enabled choice or a text input. Questions without choices accept text automatically.

Short snippets assume you have imported `treen::prelude::*` and the relevant components. Your view provides `window` and `cx`. Store input state and scroll handles in the view so they persist across renders. See [Icons and images](#icons-and-images) for asset registration.

## Runnable examples

Each preview runs the same `example.rs` file you can copy from the Gallery, including `main`, view state, and event handlers. All requests use local test data.

| Gallery page | What to try | Run from the repository root |
| --- | --- | --- |
| [Chart](examples/gallery/src/pages/chart/example.rs) | Click a month in either chart or use the arrow keys and Enter to compare desktop and mobile visits. Update desktop visits to refresh the selected month. | `cargo run --locked -p treen-gallery --example chart` |
| [Resizable](examples/gallery/src/pages/resizable/example.rs) | Drag the settings pane divider, adjust the type size in the accordion, and toggle the reading preview. | `cargo run --locked -p treen-gallery --example reading` |
| [Switch](examples/gallery/src/pages/switch/example.rs) | Toggle automatic sync mid-transition. The schedule expands and fades in using a single GPUI animation phase. | `cargo run --locked -p treen-gallery --example transition` |
| [Tooltip](examples/gallery/src/pages/tooltip/example.rs) | Compare three initial delays, then move between buttons to switch hints without waiting again. | `cargo run --locked -p treen-gallery --example tooltip_delay` |
| [Form](examples/gallery/src/pages/form/example.rs) | Submit an empty form to see validation errors. Enter a name and save. The first request fails so you can retry with the input preserved. | `cargo run --locked -p treen-gallery --example form` |
| [Table](examples/gallery/src/pages/table/example.rs) | Load rows asynchronously, sort by name or size, change pages, and search for `03` or a nonexistent file. | `cargo run --locked -p treen-gallery --example table` |
| [Select](examples/gallery/src/pages/select/example.rs) | Restore two teams by ID, add Operations (ID 3), and refresh. You can still remove the selection when the team disappears from the results. | `cargo run --locked -p treen-gallery --example select` |
| [Date Picker](examples/gallery/src/pages/date_picker/example.rs) | Choose both ends of a range and try to exceed the 31-day limit or include a blocked date. | `cargo run --locked -p treen-gallery --example date_picker` |

To use any of these examples in your own app, [add Treen](#quick-start) and copy the complete file to `src/main.rs`. The date picker uses `treen::chrono` to read the local date. See the [guide to component state and callbacks](docs/api-design.md#%E4%B8%9A%E5%8A%A1%E4%BA%A4%E4%BA%92).

## Sidebar navigation

The [Sidebar example](examples/gallery/src/pages/sidebar.rs) shows three levels of navigation. Use `SidebarItem::child` or `children` to nest destinations. Click a chevron to toggle a branch, or press Right to expand and Left to collapse. A parent with its own click handler can open a page independently of its children. Indent guides are off by default. Use `.indent_guides(true)` to show them. See [nested navigation](docs/api-design.md#多级导航) for expansion and focus behavior.

Use `.suffix(Icon::new(IconName::Lock))` for a trailing icon or `.suffix_fn(|_, cx| ...)` to build custom content for each rendered row. The [trailing slot](docs/api-design.md#行尾元素) sits before the chevron and disappears on the icon rail.

Set [section styles](docs/api-design.md#分区样式) independently with `.header_style(...)`, `.content_style(...)`, `.group_style(...)` and `.footer_style(...)`. Use `.group_with_style(...)` to override one group. Set `.group_style(|s| s.gap_1())` for spacing between rows within a group and `.content_style(|s| s.gap_2())` for spacing between groups.

The Gallery uses Sidebar for navigation. Drag its right edge to resize it from the default width of 240 px, or use the button beside the search field to show icons only. Press Tab to enter the list, move with the arrow keys, and press Enter to open a page. The **500 projects** example builds fixed-height rows on demand.

## Customize the theme

The [light](crates/theme/default.json) and [dark](crates/theme/dark.json) themes share 39 built-in colors. Both extend the [shadcn/ui Neutral palette](https://ui.shadcn.com/r/colors/neutral.json) with `destructive-foreground`, `text-selection` and three additional pairs for success, warning and info. Charts use five shades of Blue by default. Override any of `chart-1` through `chart-5` in `colors` to customize the series colors.

Use one `colors` object for built-in overrides and application colors. Omitted keys inherit from the preset. In this example, `primary` styles buttons, checked boxes, switches and progress bars. The app can use `ball.run` anywhere it needs a color.

```json
{
  "colors": {
    "primary": "#1d4ed8",
    "destructive": "#9f1239",
    "destructive-foreground": "#fff1f2",
    "sidebar-hover": "#eff6ff",
    "sidebar-hover-foreground": "#1e3a8a",
    "ball.run": "#15803d"
  }
}
```

Sidebar uses `sidebar-accent` and `sidebar-accent-foreground` for hovered, pressed and selected rows by default. The optional `sidebar-hover` and `sidebar-hover-foreground` apply only to enabled, unselected rows under the pointer. Set the fill alone to let Treen choose black or white for text and icons, accounting for transparency. Set only the foreground to keep the accent background. An explicit foreground always wins.

Color names are case-sensitive. Dots are literal characters. Every name is accepted, including misspellings. Values must be valid colors such as `#15803d` or `#15803d80`.

Use `theme::apply(source, cx)` at startup or when switching themes. Choose one of these inputs.

```rust
use std::path::Path;
use treen::theme;

// Read a file at runtime.
theme::apply(Path::new("themes/ocean.json"), cx)?;

// Use JSON text, including a file embedded at compile time.
theme::apply(include_str!("themes/ocean.json"), cx)?;

// Use a parsed object if your app already uses serde_json.
theme::apply(serde_json::json!({ "name": "Ocean", "mode": "dark" }), cx)?;
```

For a direct import, `use treen::apply_theme;` gives the same function the name `apply_theme`.
Strings always contain JSON. A `Path`, `PathBuf` or open `File` reads synchronously.
Success replaces the active theme and refreshes all windows. A read, parse or validation error returns
`theme::ThemeError` and leaves the previous theme active. For path inputs, `ThemeError::File` includes the path and the original cause.

Edit a `ThemeConfig` before applying it. The active `Theme` is read-only. Use `cx.theme().name()` and
`cx.theme().appearance()` to inspect it. To restore the current theme later, save
`let previous = cx.theme().clone();` and call `theme::apply(previous, cx)?;`.

Use `cx.theme().space().s8` for [spacing](crates/theme/README.md#spacing), `cx.theme().radius().r8` for [corner radii](crates/theme/README.md#corner-radii) and `cx.theme().icon().i16` for [icon sizes](crates/theme/README.md#icon-sizes). The number gives the default size in logical pixels at the default text scale. Use the same field names in `tokens.spacing`, `tokens.radius` and `tokens.icon` to customize each value in JSON.

Read any color by name. `color` returns `None` for a missing name, so the caller chooses the fallback. Built-in colors also have typed fields, for example `t.primary_foreground` for `primary-foreground`.

```rust
use treen::prelude::*;

fn running(cx: &App) -> impl IntoElement {
    let t = cx.theme();
    let ink = t.color("ball.run").unwrap_or(t.success);
    div().text_color(ink).child("Running")
}
```

To set colors in Rust, start with `theme::ThemeConfig::for_mode(theme::ThemeAppearance::Dark)`, call `config.colors.insert("ball.run", color)` and pass the config to `theme::apply(config, cx)`. The [Gallery](examples/gallery/src/shell/mod.rs) defines its own `brand` color in both appearances and uses it in [buttons](examples/gallery/src/pages/button.rs) and [badges](examples/gallery/src/pages/badge.rs).

Each of `destructive`, `success`, `warning` and `info` has a matching `-foreground` color for text and icons on the solid fill. When a fill changes without an explicit foreground, Treen chooses black or white for contrast. Tints and interaction states are derived at theme resolution. For example, `.destructive()` uses a tint and `.filled(ButtonVariant::Destructive)` uses the solid pair.

## Icons and images

Use `Icon` for monochrome icons that inherit the text color. Use GPUI's `img()` for multicolor SVGs, PNGs, JPEGs, and WebP images. Set an avatar image with `Avatar::new().src(...)` or add an image to a button with `.child(img(...))`.

The [Gallery](examples/gallery/src/pages/icon.rs) shows all five themed icon sizes. Use `Icon::new(IconName::Calendar).size(cx.theme().icon().i20)` for an icon that scales with the window font. Set `{"tokens":{"icon":{"i20":22}}}` to change that step to 22 px at the default text scale. Use `.with_size(px(20.))` for a fixed size. An unsized icon inherits the surrounding text size.

Built-in icons work without registration. `Checkbox` includes a check mark and a dash for its indeterminate state. Add a save icon to a button with `.icon(IconName::Save)`. The Gallery uses `IconName::ALL` to list the icons, so you can search the catalog and copy the code for any icon.

To supply a monochrome SVG, pass its bytes to `Icon::from_svg`. The path in `include_bytes!` is relative to the Rust source file.

```rust
use treen::{Button, Icon};

let invoice = Icon::from_svg(include_bytes!("../assets/invoice.svg"));
let button = Button::new("invoice").icon(invoice).label("Invoice");
```

To register a directory, enable the `embed` feature. Treen brings in `rust-embed` for you.

```sh
cargo add treen --features embed
```

For example, place `mark.svg` and `dawn.png` in your app's `assets/` directory and register it at startup.

```rust
let app = treen::application().with_assets(treen::assets!("assets"));
let mark = treen::Icon::from_path("mark.svg");
let cover = treen::gpui::img("dawn.png");
```

The directory is relative to the app's `Cargo.toml`. Debug builds read files from disk. Release builds embed the entire directory, so include only files you intend to distribute.

The catalog includes icons from [Lucide 1.73.0](https://github.com/lucide-icons/lucide/tree/1.73.0/icons) and six icons specific to Treen components. The [original license notices](crates/assets/icons/LICENSE-LUCIDE) ship with the assets.

## Project layout

Components and Gallery pages share a name. For Button, see the [public API](crates/ui/src/button/mod.rs), [renderer](crates/ui/src/button/view.rs), [variant colors](crates/ui/src/button/variant.rs), and [Gallery examples](examples/gallery/src/pages/button.rs).

| Path | Responsibilities |
| --- | --- |
| [src/lib.rs](src/lib.rs) | `treen` application entry point, prelude, and re-exports |
| [crates/ui](crates/ui/src/lib.rs) | `treen-ui` components, built-in translations, key bindings, and window integration |
| [crates/base](crates/base/src/lib.rs) | Focus, keyboard interaction, accessibility, text editing, and virtual lists |
| [crates/theme](crates/theme/src/lib.rs) | [Light and dark themes](#customize-the-theme), colors, typography, spacing, control sizes, and motion preferences |
| [crates/assets](crates/assets/src/lib.rs) | [Built-in icons and app assets](#icons-and-images), SVG licenses, and the GPUI asset source |
| [examples/gallery](examples/gallery/src/main.rs) | [Catalog](examples/gallery/src/catalog.rs), [pages and examples](examples/gallery/src/pages/), [window and navigation](examples/gallery/src/shell/), and [interaction tests](examples/gallery/src/shell/tests/) |
| [benchmarks](benchmarks/README.md) | Headless benchmarks and window comparisons with GPUI Kit and Zed |

See the [architecture guide](docs/architecture.md) for how the crates share behavior and how the Gallery uses them.

## Verification

Run these checks from the repository root. [CI](.github/workflows/ci.yml) checks both workspaces on macOS, Windows, and Linux for pushes and pull requests.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo fmt --manifest-path benchmarks/Cargo.toml --all -- --check
cargo clippy --manifest-path benchmarks/Cargo.toml --locked --workspace --all-targets --all-features --target-dir target -- -D warnings
python3 -I -m unittest discover -s benchmarks
```

Run `cargo bench-ui` for all headless benchmarks or `cargo bench-ui --bench sidebar` for the sidebar alone. See the [benchmark guide](benchmarks/README.md) for checks in the separate workspace and window comparisons with GPUI Kit and Zed.

## Contributing

Issues and pull requests are welcome. See the [contributing guide](CONTRIBUTING.md) before you start.

## License

Treen is available under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your option. The bundled Lucide and Feather icons retain their respective ISC and MIT notices. Apps can display the complete icon license text using `treen::LUCIDE_LICENSE`.
