# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.0.2](https://github.com/wekor/treen/compare/v0.0.1...v0.0.2) - 2026-12-24

### Added

- add submenus to dropdown and context menus ([#6](https://github.com/wekor/treen/pull/6))
- clicking a Field label now focuses sliders and radio groups ([#5](https://github.com/wekor/treen/pull/5))
- `treen-base` exposes the `select` and `field` modules ([#5](https://github.com/wekor/treen/pull/5))

### Fixed

- show row focus rings only for keyboard focus ([#4](https://github.com/wekor/treen/pull/4))
- Select no longer takes focus back to its trigger on close when focus has already moved elsewhere ([#5](https://github.com/wekor/treen/pull/5))

### Performance

- speed up refreshing options in large selects ([#5](https://github.com/wekor/treen/pull/5))

## [0.0.1](https://github.com/wekor/treen/releases/tag/v0.0.1) - 2026-12-22

The first release of Treen: desktop UI components for Rust, built on GPUI.

### Added

- Forms: buttons, inputs, selects, date pickers, sliders and switches
- Overlays: dialogs, sheets, menus, popovers, tooltips and notifications
- Data and layout: tables, trees, virtual lists, tabs, sidebars and resizable panels
- Light and dark themes, plus built-in icons
- Gallery app for macOS and Windows

### Known issues

- Menus and other popups can flash slightly gray as they fade in
