# Treen benchmarks

Run all commands from the repository root. The benchmarks have their own [Cargo workspace](Cargo.toml) and lockfile. Running `cargo run` still opens the Gallery, and `cargo test --workspace --all-features` covers only the main workspace.

## Headless benchmarks

These benchmarks use the same Rust toolchain as Treen. Run all headless scenarios or select a group, such as the six sidebar scenarios.

```sh
cargo bench-ui
cargo bench-ui --bench sidebar
```

The [`bench-ui` alias](../.cargo/config.toml) runs `cargo bench --locked --manifest-path benchmarks/Cargo.toml --target-dir target`. By default it builds only Treen's headless benchmarks. Use any group name from the table with `--bench`.

| Group | Scenarios | Workload |
| --- | ---: | --- |
| [card](treen/benches/card.rs) | 4 | Redraw 100 plain, covered, shadowed or clickable cards in a 2000 × 1600 window. |
| [chart](treen/benches/chart.rs) | 13 | Update 12 bar charts with 48 categories each. Mixed adds an irregular numeric axis, a seven-sample mean, a secondary line, a band and a named threshold to Solid. Compare six grouped series across five categories with and without stripes on the last series, including the legend. A separate chart tests a 256-color ramp with an automatic legend. Two list scenes compare keyed and static segmented bars. |
| [controls](treen/benches/controls.rs) | 4 | Redraw buttons, checkboxes and switches, radio buttons, and tabs. |
| [virtual_list](treen/benches/virtual_list.rs) | 28 | Open, scroll, jump, resize and append with or without following the last row across two layouts and two data sizes. |
| [table](treen/benches/table.rs) | 2 | Scroll a 10,000-row, eight-column table by wheel, then measure keyboard navigation with row activation enabled. |
| [command](treen/benches/command.rs) | 2 | Search 10,000 commands with two keywords each. Measure the first query and a two-word refinement separately. |
| [questionnaire](treen/benches/questionnaire.rs) | 4 | Initialize and submit 3 or 1,000 questions with four choices, one default selection, a text alternative and a custom validator per question. |
| [select](treen/benches/select.rs) | 8 | Refresh 10,000 options with 1,000 selections. Keep the order, reverse it, shuffle it, or swap the first and last rows. Also shuffle with 80 and 100 selections and restore the original order from a reversed menu with 1 and 10 selections. Only the requested direction is timed. Excludes option construction and drawing. |
| [theme](treen/benches/theme.rs) | 3 | Apply JSON with colors, apply JSON with colors and token overrides, or switch between two prepared themes. Each sample averages 100 changes. |
| [sidebar](treen/benches/sidebar.rs) | 6 | Render labels and icons, collapse and transition between states, and compare regular and virtualized lists of 500 items. |
| [accordion](treen/benches/accordion.rs) | 4 | Expand one or more panels with default and custom styles. |
| [interaction](treen/benches/interaction.rs) | 6 | Handle keyboard input and redraw split panes, collapsible sections, accordions, and sliders. |

The drawing benchmarks use GPUI's `HeadlessAppContext` and `NoopTextSystem`. Command, Questionnaire, Select, and Theme measure state updates in a `TestAppContext` without drawing. These measurements exclude system font shaping, GPU presentation, and device input latency.

Run `cargo bench-ui --bench questionnaire` for elapsed time or add `--features window,memory` for pairs of allocation counts and total requested Rust heap bytes. Each case uses 10 warm-up iterations and 100 samples. Mount starts after question construction and includes schema checks and setup of the first question. Submission starts on the last question and includes validation of all items and delivery of the answers. The intervening questions stay unmounted.

## Tab bars

The [runner](tabs.py) builds both Release binaries with the same GPUI features and starts a new process for every case and round. It alternates library order, checks the first frame's glyph count and scale, and saves individual runs and medians as CSV. The default is seven rounds. Pass case names to select a subset.

```sh
python3 benchmarks/tabs.py --kind cpu --reps 11
python3 benchmarks/tabs.py --kind heap
python3 benchmarks/tabs.py --kind cold segmented underline pill outline plain folder
python3 benchmarks/tabs.py --kind native segmented underline pill outline plain folder
```

The [shared page](harness/src/tabs.rs) uses the library's normal window root. The six styles have four Chinese labels, counts and two filter placeholders. Selection advances every 24 frames. Kit uses its trailing slot for counts and its Tab style for Plain. `text4` omits counts. `click4` alternates clicks between the first two tabs. `keyboard4` alternates Right and Enter, including key release. Both check selection after every input. In the wide cases all 30 items fit. `text30` and `count30` rotate selection on each frame, and `update30` keeps the first tab selected while updating all counts.

- **cpu** and **heap** use real system text at 2× in a headless window. After five blank draws, both resolve the same system font before mounting any tabs. This step belongs to the benchmark only. `startup_ns` includes library initialization, the blank window (`setup_ns`), font preparation (`prepare_ns`) and the first tab draw (`first_ns`). It excludes creation of the shared GPUI context. **cold** skips explicit font preparation to show where each library pays for the first text. Compare its cumulative CPU when evaluating startup.
- The [sampler](harness/src/tabs/measure.rs) warms up for 120 steps and measures 600. Each step advances the test clock by 16,667 µs, runs pending frame callbacks, dispatches any input and redraws. `cpu_mean_ns` is mean process CPU per step on macOS and Linux. `elapsed_p50_ns` and `elapsed_p95_ns` are wall time per step. `remount_ns` is the median CPU for nine mounts separated by five blank frames.
- **heap** installs a counting allocator in a separate build. First-mount heap deltas start after font preparation. `bytes_mean` counts total requested Rust bytes per step. `live_bytes` compares the final mounted heap with the warm page after removal. `removed_bytes` compares that empty page to the initial empty page. `remount16_bytes` and `remount128_bytes` track additional retained bytes after repeated mount and removal cycles. At each of these three empty checkpoints, the corresponding `*_bins` column records the size of GPUI's draw-time histogram. Check the individual runs for expansion of this histogram before attributing growth to the tabs. The runner keeps all samples.
- **native** measures a hidden platform window from the application callback through window creation with the tabs already mounted. It uses normal lazy loading and excludes presentation to the display. On macOS, the timing builds also report whole-process physical footprint in bytes at the indicated checkpoints. These values include native allocations and the rest of the process.

## Typography memory

```sh
cargo bench-ui --workspace --bench typography_memory --features memory
```

Treen and Kit each render 16 distinct labels with selection off and on. The body text mixes Chinese and English. The same commands appear in 440 px and 140 px columns to isolate the cost of wrapping. Kit uses a Label with matching monospaced font, padding, background and corner radius.

The [typography benchmark](harness/src/memory/typography.rs) mounts each library's normal window root, including its selection and clipboard handlers. The empty scene keeps the same root. Each sample must render once. Before printing a nonempty result, the benchmark drags over the first label and sends the platform copy shortcut. It checks that a prefix reaches the test clipboard with selection enabled and that the clipboard stays unchanged with selection disabled. These checks run after sampling.

Both libraries use the [shared heap sampler](harness/src/memory.rs) and the [chart memory columns](#chart-memory). Per-frame requests include the window root. Compare each library with its own empty scene and separate allocation traffic from live bytes after warm-up and removal. This benchmark excludes CPU timing, startup and whole-process memory.

## Notification memory

```sh
cargo bench-ui -p treen-bench --bench notification_memory --features window,memory
```

The [notification benchmark](treen/benches/notification_memory.rs) reuses one headless window with system fonts at 1,200 × 800 logical pixels and 2× scale. Each cycle shows three messages and lets them expire. It reports live Rust heap growth after 128 and 1,024 cycles relative to the first dismissal. Growth of 16 KiB or more between those checkpoints fails the run. The counter excludes native allocations and process RSS.

## Chart memory

```sh
cargo bench-ui --workspace --bench chart_memory --features memory
```

This runs Treen and Kit in separate processes. Both use the [same sampler](harness/src/memory.rs), a blank control, and the `chart` and `chart_static` scenes described below. Treen also runs the [eleven bar chart workloads and two track lists](treen/benches/chart/board.rs). The headless window uses system fonts at 1200 × 960 logical pixels and 2× scale. Only these benchmark binaries install a counting allocator. Run timing benchmarks separately.

Each scene warms up for 120 frames, draws four blank frames to establish a baseline, warms up again for 120 frames, then samples 600 redraws. The CSV columns measure requests to the Rust global allocator across all threads. They exclude native font allocations outside Rust, GPU memory, and allocator overhead. They do not measure process RSS.

| Columns | Meaning |
| --- | --- |
| `allocs_p50`, `allocs_p95`, `bytes_p50`, `bytes_p95` | Percentiles of allocation counts and total bytes requested per frame. A reallocation counts as a new request for its full new size. |
| `live_bytes`, `frame_high_bytes` | Live bytes above the blank baseline at the end and at the highest sampled frame boundary, including the start. Peaks within a frame can be higher. |
| `growth_bytes` | Change in live bytes over the 600 sampled frames. |
| `removed_bytes` | Live bytes above the baseline after switching to a blank page for four frames. Compare with the blank control to account for framework capacity. |
| `remount_growth_bytes` | Further change in live bytes after eight more cycles of two scene frames and four blank frames. |

### Static tracks

Run `cargo bench-ui -p treen-bench --bench chart` and `cargo bench-ui -p treen-bench --bench chart_memory --features memory,window` to compare `KeyedTracks` with `StaticTracks`.
Each draws 100 rows of four segments, including two stripes, with the same 240 × 10 px dimensions and changing values.
The keyed case disables interaction. The static case skips chart identity and cursor state.
The timing run uses a no-op text system. The memory run counts Rust allocations independently of process memory.

## Streaming charts

Run the [moving window benchmark](treen/benches/chart_scale.rs) once per process. Pass the case, initial point count and update count. The defaults are `rows 100000 60`. Use a separate build with `memory` for Rust heap measurements.

```sh
cargo bench-ui -p treen-bench --bench chart_scale --features hover,window -- rows-detail 1000000 60
cargo bench-ui -p treen-bench --bench chart_scale --features hover,window -- indexed-detail 1000000 60
cargo bench-ui -p treen-bench --bench chart_scale --features hover,window -- indexed-detail 1000000 60000
cargo bench-ui -p treen-bench --bench chart_scale --features hover,window,memory -- indexed 1000000 10000
```

- `rows-detail` and `indexed-detail` draw the same linear trace over the latest 1,024 observations, with no sampling. They compare a borrowed deque and `LineChart` with bounded `ChartData` and `LayerChart`.
- `rows` and `indexed` show the full history. The first uses the standard smooth line and dense path reduction. The second explicitly sets 1,024 extrema buckets. The resulting geometry differs.
- `adaptive` omits the bucket count. `mean` plots a trailing seven-observation average at 1,024 buckets. Compare updates separately from the initial derivation.
- `aligned` and `sparse` render four 1,024-bucket lines with shared or interleaved coordinates. `ohlc` joins four price series with a budget of 1,024 candles. `ohlc-exact` keeps every complete period. All four cases advance each source once per update.
- `late` imports `n` samples with the two observations in each adjacent pair reversed. The bounded source keeps the latest 1,024 observations. Subsequent updates arrive in order. Compare load cost and retained memory with the same case before and after changing the import.
- `scatter` uses the indexed overview with markers. `inspect` also enables the x axis and holds the pointer at (480, 39). Moving data may trigger extra tooltip renders.
- `column` uses unsampled scatter points at a single x coordinate. Every update evicts one row and appends a point at the same x. This exercises duplicate identities and the screen-space hit index together.
- `hit-column` warms the same data, then alternates the pointer by one logical pixel over the same marker without changing any rows. It checks that no page rebuild occurs during the measured period. Use at least 10,000 pointer moves.

The 960 × 360 headless window runs at 2× with `NoopTextSystem` and reduced motion. After five blank draws, the benchmark measures data creation and the first draw separately. Ten warm-up updates precede measurement. Except for `hit-column`, each update evicts the oldest sample, appends one, then drains GPUI work. Every data update must render. GPU presentation and system font shaping are excluded.

```text
case,n,steps,load,mount,per_update,allocs,total_memory,memory_vs_blank,growth,high_growth,p50_ns,p95_ns,paths,quads,renders
```

Timing builds report process CPU nanoseconds on macOS and Linux for `load`, `mount` and mean `per_update`, plus whole-process physical footprint in bytes on macOS. Unavailable counters and `allocs` read zero. Memory builds report cumulative allocated Rust bytes for each phase, mean allocation count per update and live Rust heap in bytes. Both use the end value for `total_memory`, its difference from the blank window for `memory_vs_blank` and its difference from the warm window for `growth`. The sampled high water mark `high_growth` is relative to the warm window, checked every 100 updates and at the end. The percentiles measure wall time per update. Primitive counts describe the first draw and `renders` counts measured page renders.

## Linked chart interaction

Run [chart_interaction](treen/benches/chart_interaction.rs) once per process. Arguments select the workload, points per panel and panel count (1 to 12). The default is `shared 2048 12`. At 2× scale, a 1080 × 800 window holds twelve 360 × 200 panels. The harness warms up for 120 inputs and measures 600 further inputs with reduced motion enabled.

```sh
cargo bench-ui -p treen-bench --bench chart_interaction --features hover,window -- shared 2048 12
cargo bench-ui -p treen-bench --bench chart_interaction --features hover,window,memory -- brush 2048 12
cargo bench-ui -p treen-bench --bench chart_interaction --features hover,window -- gpu 2048 12
```

- Append `-exact` to `shared` or `pan` to turn sampling off on all panels and compare the same point count across builds.
- `off`, `separate` and `shared` move the pointer between two x positions with no viewport, independent viewports or one shared viewport. They check the active panel and verify that tooltip values change.
- `brush` holds Shift and drags the selection. `pan` begins at half the full range and drags the visible window. Each input must change the selection or range.
- `control` and `a11y` use the same GPUI test context, with accessibility disabled and enabled respectively. The active case checks every panel's accessible name after timing. Compare these two cases together because their text system differs from the platform headless workloads.
- `gpu` requires a headless platform renderer with timing counters. Submit one scene per input, drain the GPU after at most three frames and report GPU p50 and p95 separately on stderr. Shader invocation counts are optional. Wall time includes batch completion. These measurements exclude the native compositor and monitor refresh.

```text
case,n,panels,cost,allocs,total,p50_ns,p95_ns,touched,active_builds,all_builds
```

Timing builds report process CPU nanoseconds per input and ending process footprint in bytes on macOS. Allocation builds report Rust bytes and allocations per input and ending live Rust heap bytes. The last three columns count distinct panels rebuilt during the measurement, first-panel builds per input and all panel builds per input.

## Chart hover

The [shared hover benchmark](harness/src/hover.rs) runs [Treen](treen/benches/chart_hover.rs) and [GPUI Kit](kit/benches/chart_hover.rs) in separate processes. Run the timer and counting allocator separately.

```sh
cargo bench-ui --workspace --bench chart_hover --features hover
cargo bench-ui --workspace --bench chart_hover --features hover,memory
```

Replace `--workspace` with `-p treen-bench` or `-p kit-bench` to select one library. Append `-- cached-2048` to run a single case. For process-level comparisons, build both together with `--no-run`, launch each executable in a fresh process per case and alternate the library order across runs.

Each page has twelve 360 × 200 panels at 2× scale and uses system fonts with reduced motion. Kit owns the row indices and reads the shared rows through accessors. Treen takes a borrowed iterator. The line cases use 48 or 2,048 rows per chart. Both libraries draw their default smooth curve, a solid grid, five y labels spanning 0 to 120, and a one-series tooltip. Kit requests 10 or 7 x labels to approximate Treen's automatic density on the measurement Mac.

| Case | Category labels | Pointer during mounting |
| --- | --- | --- |
| `inline-48`, `inline-2048`, `cached-48`, `cached-2048` | Same on all charts | Outside |
| `cached-distinct-48`, `cached-distinct-2048` | Different on each chart | Outside |
| `cached-hovered-48`, `cached-hovered-2048` | Different on each chart | Over the first chart |
| `cached-wave-2048`, `cached-zigzag-2048` | Same on all charts | Outside |

The [other chart cases](harness/src/hover/charts.rs) follow the `cached-distinct` setup with separate labels and data per panel and the pointer outside during mounting. Use the same case name for both timing and memory.

| Cases | Input per panel and configuration |
| --- | --- |
| `area-48`, `area-2048` | One filled series with the line chart's axes |
| `line-reference-48` | A line series with a dashed reference at 65 in the 0–120 domain, between grid lines. |
| `line-tooltip-48` | A line series with custom tooltip content. Both callbacks return a GPUI div containing the selected value to two decimal places. |
| `horizontal-48` | One horizontal bar per row. The pointer moves vertically. |
| `sankey-labels-30` | 30 unique nodes all labelled "Node". The same 24 links and two pointer targets as `sankey-30`. |
| `bar-gradient-48`, `bar-gradient-192`, `bar-gradient-2048` | Same data as the solid bars with a row-dependent tip color and a gradient from 0 to 100 in axis units. |
| `bar-identity-2048` | Treen returns the original fill from a geometry callback. Compare rectangle counts and CPU time with `bar-2048`. |
| `bar-window-8192` | Treen selects 64 visible bars from a sorted slice of 8,192 using `new_visible`. Labels and row-dependent fills use the original indices. |
| `bar-wide-48`, `bar-wide-2048` | Treen translates the same heights to a narrow interval ending at `u128::MAX`. Check the original readings by formatting after exact subtraction. Enable `decimal` on `treen-bench` for the same workload above 2^53 with four decimal places. |
| `bar-48`, `bar-192`, `bar-2048` | One series, solid fills, five y labels. Bars are rounded at 48 and 192 rows. |
| `candle-48`, `candle-192`, `candle-2048` | Identical open, high, low and close values, x labels only, no grid. Both adapters draw square bodies. |
| `pie-8`, `pie-48`, `donut-8`, `donut-48` | Slices without an external legend, 96 px outer radius, 0% or 60% hole |
| `radar-8`, `radar-24` | One series, labeled spokes, four rings, maximum 100 |
| `sankey-10`, `sankey-30` | 10 or 30 nodes with 8 or 24 links. Nodes are 12 px wide with a 4 px gap and 2 px corner radius. Hover the top and bottom sources. |
| `segmented-8`, `segmented-48` | One 16 px high segmented bar per panel, Treen only. Use `-p treen-bench`. |

The harness checks that the initial scene contains the expected marks. At 48 and 192 rows it counts distinct bar or candle bounds, excluding grid lines and repeated strips of rounded quads. At 2,048 rows both bars and candle bodies are narrower than a device pixel before clamping. Treen groups prices by device column (first open, highest high, lowest low, last close) and preserves both bar extremes relative to the baseline for a single uniform series without stacking or targets. Pointer input still selects individual rows. Treen merges adjacent solid bars, candle wicks or candle bodies only within the same layer and only when their colors and painted edges match on the device pixel grid. The dense checks sum painted widths so a merged run counts for all its columns. The candle check runs after the first mount timer stops. Some Kit marks snap to zero width and are clipped by GPUI. The two dense cases stress the same input with different visible output. Compare them separately from the regular cases. The `paths`, `quads` and `glyphs` columns record whole-page scene primitives on first mount. GPUI can split one rounded rectangle into several quads.

The 48-row reference, custom tooltip and horizontal cases pad category numbers to two digits. On macOS at 2× the two line cases show nine category labels and the horizontal case shows seven. The Kit adapter sets the corresponding tick counts to match the number of glyphs on the first frame. The libraries still choose their own tick positions, margins and plot geometry.

Most cases use a rounded sine wave plus a small linear ramp. At high density this produces many nearly straight runs. The wave case uses the unrounded signal. The zigzag case adds alternating offsets of +1 and −1 to the unrounded wave so every interior sample is a turning point. For smooth line runs with more turns than device columns, Treen draws the first and last points and connects each column’s extremes in source order with round joins. This reduces stroke geometry only. Areas, markers, tooltips and keyboard navigation still use the original samples.

The `inline` cases rebuild all 12 charts in the host. All other cases use Treen's `ChartView` or a host-supplied GPUI `Entity::cached` around each Kit chart. Before a mount the harness moves the pointer on the empty page. It then mounts the charts and delivers the next frame so both libraries finish any pending tooltip update. Each mount checks the tooltip and the number of chart builds (12 outside, 13 with the tooltip). Each unmount checks that no plot paths or quads remain and only the host owns the input rows.

For startup measurements launch a fresh process for **each** case. The CPU columns use the process clock on macOS and Linux. The harness resolves the same system font before the first chart in both libraries.

- `theme_ns` covers theme setup and pending initialization work. `startup_ns` includes that setup, font resolution, the empty window and input rows, and the first mount. `first_ns` covers just the mount. These intervals overlap.
- `first_hover_ns` measures the first pointer change on the initial mount. This is the first of the 120 warm-up events. It includes any work deferred until interaction.
- `remount_ns` is the median of nine mounts after the hover samples. Removal, pointer positioning and four changes after each mount fall outside the timing interval. `warm_first_ns` and `warm_second_ns` measure the first two of these changes separately as medians over the same nine mounts. They distinguish one-time initialization from work repeated on each new chart.
- After 120 warm-up events the timer samples 600 switches between two categories on the first chart. Each event must change the tooltip value and run exactly 12 or 1 builders. `cpu_mean_ns` is the average process CPU time per change. Elapsed percentiles include event dispatch and CPU-side drawing. GPU presentation is outside the measurement.

The counting allocator runs separately. `first_bytes` and `remount_bytes` measure cumulative requests during the first mount and the median of nine repeat mounts. `first_live_bytes` measures the live heap immediately after the first mount relative to the initial empty page, before the warm-up events. `live_bytes` is the live heap after the hover samples relative to the warm, unmounted page. `live_from_initial` uses the empty page before the first mount and includes retained caches. Both baselines keep the host's source rows. `remount16_bytes` and `remount128_bytes` track further growth after 16 and 128 cycles of mounting, changing category four times and unmounting. Their baseline is the warm unmounted page after the hover samples. Use `unmounted_from_initial` to compare the final live heap after 128 removals relative to the original empty page. It equals `live_from_initial - live_bytes + removed_bytes + remount128_bytes`. The measurements cover tracked Rust heap allocations, excluding GPU memory and process-wide RSS.

The memory run also samples the same initial pointer change as `first_hover_ns`. The CSV columns `first_hover_allocs`, `first_hover_bytes` and `first_hover_live_bytes`, give its allocation count, cumulative bytes requested and net change in live bytes. This includes deferred work such as font setup and path caching. The live change can include releases of earlier allocations.

## Window benchmarks

Use Python 3.9 or later and a graphical desktop. The [runner](run.py) uses only the Python standard library and builds the apps in release mode. Use `--list` to build the selected apps and list their scenes without opening windows.

```sh
python3 -I benchmarks/run.py --list
python3 -I benchmarks/run.py button_group
python3 -I benchmarks/run.py chart chart_static --reps 4
python3 -I benchmarks/run.py sidebar
python3 -I benchmarks/run.py --zed menu submenu
python3 -I benchmarks/run.py --treen-only calendar --reps 1
```

The default comparison runs Treen and GPUI Kit 1.1.0. Add `--zed` to include Zed where supported, or use `--treen-only` to run Treen alone. Each app runs in a separate process with the same [GPUI 0.3.0 timing code](harness/src/lib.rs) and [workloads](harness/src/spec.rs).

[Treen](treen/src/scenes/mod.rs) has 59 window scenes. [GPUI Kit](kit/src/scenes/mod.rs) supports 57 of them and [Zed](zed/src/scenes.rs) supports 27. The runner skips missing implementations and marks them `unavailable` in the report.

`button_group` draws 100 outlined groups of three independently clickable buttons in five columns. Zed offers a two-part split button and a toggle group with selection semantics. The runner skips this comparison for Zed.

`tabs` and `tabs_count` rotate selection on every frame. The latter displays fixed counts.
`tabs_update` keeps the first tab selected and increments every count on every frame, including changes in digit length.
Kit uses a muted text suffix because it has no dedicated tab count.

The `select` scene gives Treen and Kit the [same 1,000 text options](harness/src/shared.rs). Each label doubles as its value. Earlier Treen runs allocated a separate ID string per option. The [Select refresh benchmark](treen/benches/select.rs) still exercises independent IDs and labels.

The `tree` scene builds the same expanded hierarchy in Treen and Kit. Zed renders a flat list of labels with indentation. Compare its scrolling cost separately from the cost of building a tree model.

The [Treen](treen/src/scenes/chart.rs) and [Kit](kit/src/scenes/chart.rs) chart scenes each redraw four bar, four line, and four area charts with 48 values apiece. `chart` changes the values every frame. `chart_static` redraws the same values. Both show two axes and a solid grid. Kit uses 10 category labels and 6 value labels to match Treen’s automatic spacing at 360 px on macOS. Check the label counts if the font or chart size changes.

Rerun both chart scenes after changing the implementation or upgrading Kit. Record the Treen revision and [locked Kit version](Cargo.lock) with the results.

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
