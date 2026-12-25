# Treen benchmarks

Run all commands from the repository root. The benchmarks have their own [Cargo workspace](Cargo.toml) and lockfile. Running `cargo run` still opens the Gallery, and `cargo test --workspace --all-features` covers only the main workspace.

## Headless benchmarks

These benchmarks use the same Rust toolchain as Treen. Run all 53 scenarios or select a group, such as the six sidebar scenarios.

```sh
cargo bench-ui
cargo bench-ui --bench sidebar
```

The [`bench-ui` alias](../.cargo/config.toml) runs `cargo bench --locked --manifest-path benchmarks/Cargo.toml --target-dir target`. By default it builds only Treen's headless benchmarks. Use any group name from the table with `--bench`.

| Group | Scenarios | Workload |
| --- | ---: | --- |
| [card](treen/benches/card.rs) | 4 | Redraw 100 plain, covered, shadowed or clickable cards in a 2000 × 1600 window. |
| [controls](treen/benches/controls.rs) | 4 | Redraw buttons, checkboxes and switches, radio buttons, and tabs. |
| [virtual_list](treen/benches/virtual_list.rs) | 20 | Open, scroll, jump to an item, and resize lists across two layouts and two data sizes. |
| [table](treen/benches/table.rs) | 2 | Scroll a 10,000-row, eight-column table by wheel, then measure keyboard navigation with row activation enabled. |
| [command](treen/benches/command.rs) | 2 | Search 10,000 commands with two keywords each. Measure the first query and a two-word refinement separately. |
| [select](treen/benches/select.rs) | 2 | Refresh 10,000 options with 1,000 selections in stable or alternating reverse order. Excludes option construction and drawing. |
| [theme](treen/benches/theme.rs) | 3 | Apply JSON with colors, apply JSON with colors and token overrides, or switch between two prepared themes. Each sample averages 100 changes. |
| [sidebar](treen/benches/sidebar.rs) | 6 | Render labels and icons, collapse and transition between states, and compare regular and virtualized lists of 500 items. |
| [accordion](treen/benches/accordion.rs) | 4 | Expand one or more panels with default and custom styles. |
| [interaction](treen/benches/interaction.rs) | 6 | Handle keyboard input and redraw split panes, collapsible sections, accordions, and sliders. |

The drawing benchmarks use GPUI's `HeadlessAppContext` and `NoopTextSystem`. Command, Select, and Theme measure state updates in a `TestAppContext` without drawing. These measurements exclude system font shaping, GPU presentation, and device input latency.

## Window benchmarks

Use Python 3.9 or later and a graphical desktop. The [runner](run.py) uses only the Python standard library and builds the apps in release mode. Use `--list` to build the selected apps and list their scenes without opening windows.

```sh
python3 -I benchmarks/run.py --list
python3 -I benchmarks/run.py sidebar
python3 -I benchmarks/run.py --zed menu submenu
python3 -I benchmarks/run.py --treen-only calendar --reps 1
```

The default comparison runs Treen and GPUI Kit 1.0.0. Add `--zed` to include Zed where supported, or use `--treen-only` to run Treen alone. Each app runs in a separate process with the same [GPUI 0.3.0 timing code](harness/src/lib.rs) and [workloads](harness/src/spec.rs).

[Treen](treen/src/scenes/mod.rs) has 50 window scenes. [GPUI Kit](kit/src/scenes/mod.rs) supports 49 of them and [Zed](zed/src/scenes.rs) supports 27. The runner skips missing implementations and marks them `unavailable` in the report.

The `menu` scene traverses a 200-command dropdown. The `submenu` scene cycles through three panels of 12 items each using one arrow key per frame. A custom row checks that the deepest panel and the original root both render during each cycle.

### Set up Zed

The first run with `--zed` uses Git to check out a [pinned Zed revision](https://github.com/zed-industries/zed/tree/ea378e1a69fad0984c8507b5dfa1f3e126348d6c) in `target/zed-ea378e1/`. The runner applies the [GPUI compatibility patch](zed/gpui.patch) only to that copy. To reuse a local repository containing this revision, set `ZED_SOURCE` to its path.

The runner verifies the cached checkout on subsequent runs. If you have edited the cached files, move that directory aside before retrying. See [Zed's UI crate manifest](https://github.com/zed-industries/zed/blob/ea378e1a69fad0984c8507b5dfa1f3e126348d6c/crates/ui/Cargo.toml) for its license.

### Reproduce a comparison

Keep the primary display unlocked, the benchmark window visible, and the refresh rate stable. Avoid compiling or running other intensive tasks during measurements. We primarily test window benchmarks on macOS. Some scenes use macOS shortcuts and fonts, so compare runs on the same platform with the same workload.

The runner calibrates the display's refresh period with the `minimal` scene. By default, it runs each scene five times and rotates which app runs first. Each run warms up for 120 frames and measures the next 600.

If the median frame interval differs from the calibrated period by more than 5%, the runner retries up to twice. It keeps slower runs when median draw time consumes at least 60% of the period, so heavy scenes can still show missed refreshes. An incomplete sample, process failure, or timeout stops the run.

Omit scene names to run the full suite, including ten first-frame measurements per app for each of `minimal` and `form`. Use `--startup 0` to skip these measurements. When you name individual scenes, the runner measures steady-state drawing by default.

```sh
python3 -I benchmarks/run.py --zed badge --reps 5 --out benchmarks/results/badge
python3 -I benchmarks/run.py --summarize --out benchmarks/results/badge
```

### Read the results

By default, the runner creates `benchmarks/results/<timestamp>/`. It saves each sample to `raw.json` and writes `summary.json` and `table.md` when the run finishes. It refuses to overwrite an existing `raw.json`. Use `--summarize` to regenerate reports after an interruption without rebuilding the apps.

The p50, p95, and p99 values are the 50th, 95th, and 99th percentiles. For each percentile, the summary reports the median across valid runs. A paired comparison counts a win only when both apps have valid measurements in the same round.

## Check the benchmark workspace

These checks cover the shared harness, Treen, GPUI Kit, and the Python runner. They do not open windows. The optional Zed adapter uses a separate manifest and requires the pinned checkout.

```sh
cargo fmt --manifest-path benchmarks/Cargo.toml --all -- --check
cargo clippy --manifest-path benchmarks/Cargo.toml --locked --workspace --all-targets --all-features --target-dir target -- -D warnings
python3 -I -m unittest discover -s benchmarks
```

The Python tests cover run order, sample validation, retries, and pairing results from the same round.
