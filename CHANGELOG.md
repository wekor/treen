# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.0.5](https://github.com/wekor/treen/compare/v0.0.4...v0.0.5) - 2026-12-31

### Added

- support empty date pickers and show input placeholders in the Gallery ([#28](https://github.com/wekor/treen/pull/28))
- add Questionnaire and virtualize the Gallery sidebar ([#27](https://github.com/wekor/treen/pull/27))
- share tooltip timing across controls in each window ([#26](https://github.com/wekor/treen/pull/26))
- add ButtonGroup for related actions and split buttons ([#25](https://github.com/wekor/treen/pull/25))
- support text selection and copying in Typography ([#22](https://github.com/wekor/treen/pull/22))

### Documentation

- show each Gallery component before its workflows ([#23](https://github.com/wekor/treen/pull/23))

## [0.0.4](https://github.com/wekor/treen/compare/v0.0.3...v0.0.4) - 2026-12-30

### Added

- add charts ([#21](https://github.com/wekor/treen/pull/21))
- [**breaking**] refine component styles and default digits ([#20](https://github.com/wekor/treen/pull/20))
- improve tables, trees and virtual columns ([#19](https://github.com/wekor/treen/pull/19))
- add tab variants and panels ([#18](https://github.com/wekor/treen/pull/18))
- add notification positions and improve overlays ([#16](https://github.com/wekor/treen/pull/16))
- [**breaking**] replace clickable with Pressable ([#15](https://github.com/wekor/treen/pull/15))

### Fixed

- improve text input and select ([#17](https://github.com/wekor/treen/pull/17))
- let sheet padding and gap replace the built-in insets ([#13](https://github.com/wekor/treen/pull/13))

## [0.0.3](https://github.com/wekor/treen/compare/v0.0.2...v0.0.3) - 2026-12-25

### Added

- add a command palette ([#12](https://github.com/wekor/treen/pull/12))
- [**breaking**] rename theme tokens and restyle components ([#10](https://github.com/wekor/treen/pull/10))

## [0.0.2](https://github.com/wekor/treen/compare/v0.0.1...v0.0.2) - 2026-12-24

### Added

- add counts to tabs ([#8](https://github.com/wekor/treen/pull/8))
- add a vertical layout to the stepper ([#7](https://github.com/wekor/treen/pull/7))
- add submenus to dropdown and context menus ([#6](https://github.com/wekor/treen/pull/6))

### Fixed

- show row focus rings only for keyboard focus ([#4](https://github.com/wekor/treen/pull/4))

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
