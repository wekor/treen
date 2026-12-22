# treen-assets

Treen's built-in SVG icons work without registration. To register your own asset directory with GPUI, enable the `embed` feature and use the `assets!` macro.

Apps that depend on [`treen`](https://github.com/wekor/treen) already have access to these assets. Use `treen::IconName` to select an icon and `treen::LUCIDE_LICENSE` to display the Lucide and Feather license notices.
