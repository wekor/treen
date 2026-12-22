# Contributing to Treen

Bug reports, fixes, documentation and new examples are welcome. English and Chinese are both fine in issues and pull requests.

## Before you start

- Report a bug by opening an [issue](https://github.com/wekor/treen/issues) with your operating system, the Treen version and a small example that reproduces it. Add a screenshot for visual problems.
- Send small fixes directly as a pull request.
- Open an issue first for a new component, a public API change or a new dependency, so we can agree on the design before you write the code.

## Set up

Fork the repository, clone your fork and start the Gallery.

```sh
cargo run --locked -p treen-gallery -- Button
```

Treen needs Rust 1.100 or later. On Linux, also install the system packages listed in the [CI workflow](.github/workflows/ci.yml).

## Make a change

- Read the [architecture guide](docs/architecture.md) (in Chinese) and [AGENTS.md](AGENTS.md) to find the crate that owns the behavior.
- Follow the neighboring code. Write code comments and READMEs in English.
- Add or update a test when behavior changes. Update the matching Gallery page when a component changes.
- Keep each pull request to one topic.

## Open a pull request

Run the [verification commands](README.md#verification), then open a pull request against `main`. Describe what changed and why, and attach before and after screenshots for visual changes.

CI runs the same checks on macOS, Windows and Linux. A maintainer has to approve the CI run for your first contribution. Maintainers handle version numbers and releases.

Release notes come from commit titles, so start them with a type such as `feat: add a color picker`, `fix: keep the menu open while scrolling` or `docs: explain themes`.

## License

Unless you state otherwise, any contribution you intentionally submit for inclusion in Treen is dual licensed under the [MIT License](LICENSE-MIT) and the [Apache License 2.0](LICENSE-APACHE), without any additional terms or conditions.
