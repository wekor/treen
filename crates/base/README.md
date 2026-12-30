# treen-base

This crate handles focus, keyboard input, text editing, accessibility, and virtual lists for GPUI controls. You can reuse these behaviors in custom controls while choosing your own layout and styling.

Call `treen_base::bind_keys(cx)` when using Base on its own. `treen::init` installs these defaults for UI windows. Both entry points share the application's keymap, preserve host overrides and support reinstalling defaults after a reset.

Use `ListRevision::item_id` for items identified only by position. Advance the revision when replacing or filtering the data so a pending press cannot activate a replacement. Give the viewport and header stable IDs. When records already have stable keys, use those keys directly to preserve focus and child state across reorders.

For a modal stack, pair `ModalFocus::open_in` with `ModalFocus::return_target` to skip controls removed while the modal was open. Use `TreeState::selection` once per render and `tree::Selection::row` to expose the visible ancestor when a selected branch folds.

Use `ToastQueue` and `ToastFocus` for timed messages that users can enter and leave with the keyboard. The `feedback` module provides accessible messages and progress indicators. For tables with virtualized columns, `table::CellFocus` keeps focused controls available during horizontal scrolling.

Use `treen_base::Transition` to animate a value that may change while an animation is running. It uses GPUI's clock and element state. Supply a duration and easing curve directly, with no theme dependency.

Apps that depend on [`treen`](https://github.com/wekor/treen) can access these APIs through `treen::base`.
