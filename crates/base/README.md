# treen-base

This crate handles focus, keyboard input, text editing, accessibility, and virtual lists for GPUI controls. You can reuse these behaviors in custom controls while choosing your own layout and styling.

Use `treen_base::Transition` to animate a value that may change while an animation is running. It uses GPUI's clock and element state. Supply a duration and easing curve directly, with no theme dependency.

Apps that depend on [`treen`](https://github.com/wekor/treen) can access these APIs through `treen::base`.
