# Treen

Run Cargo from the repository root. The default member is `treen-gallery`. Use `--workspace` to check all six packages.
Read the neighboring implementation and its tests before changing a module. Keep public API changes in sync with
the Gallery and any local host involved in the task.

- `crates/base` owns interaction, focus, text editing and accessibility. Keep it independent of styling and native backends.
- `crates/ui` owns reusable views, component text and keyboard bindings. Use the corresponding Base behavior.
  Put translatable text in `crates/ui/locales` and keep the active locale under the host's control.
- `crates/theme` owns common colors, metrics and animation preferences. Keep application-specific colors and storage
  in the host. Use `cx.theme()` in renderers and use `cx.reduce_motion()` for motion preferences.
- `crates/assets` owns built-in SVGs, their names and attribution, and the optional GPUI asset source for
  application directories. Keep `icons/` paths in sync. Built-in icons must work without host registration.
- `examples/gallery` demonstrates the same controls with local examples. Keep samples independent of any host application.

Use Rust 2024 and the repository rustfmt configuration.
Write code comments and READMEs in English. Write design documents in Chinese.
Check changes with `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`
and `cargo test --workspace --all-features`.
Check the separate benchmark workspace with
`cargo clippy --manifest-path benchmarks/Cargo.toml --locked --workspace --all-targets --all-features --target-dir target -- -D warnings`.
For visual checks use `cargo run -p treen-gallery -- Button` or another catalog name. Measure performance claims
with a consistent build and workload.

## Component development and optimization

Follow these steps for every new component and every change to an existing component.

1. Before coding, read the relevant Rust and GPUI implementations. Compare how Kit and Zed solve the same
   problem where applicable, including the underlying primitives when they have no equivalent component.
2. Estimate CPU work, allocation count and size, retained memory, and drawing cost for a representative workload.
   Separate one-time costs from per-frame and per-item costs. For an optimization, identify the bottleneck
   and estimate the maximum likely saving before changing the code.
3. Choose the simplest implementation that meets the requirements. Use idiomatic Rust and native GPUI APIs.
   Keep the public API small. Avoid duplicating framework behavior or adding complexity for marginal gains.
4. Verify the estimates with repeatable CPU and memory benchmarks under the same build settings and workload.
   Compare against the previous implementation and equivalent reference components where available.
   Report Rust heap usage and whole-process memory separately. Check visuals, pointer and keyboard interaction,
   and accessibility. Keep an optimization only when its measured benefit justifies its complexity and it
   preserves the intended behavior.
