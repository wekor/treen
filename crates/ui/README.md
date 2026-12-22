# treen-ui

This crate implements Treen components, window initialization, key bindings, and built-in translations. Its default styles follow [shadcn/ui](https://ui.shadcn.com/). The host app selects the platform and locale.

Depend on [`treen`](https://github.com/wekor/treen) and import components with `use treen::{Button, Sidebar, SidebarItem, prelude::*};`. Use `treen::gpui` for other native types and `treen::application()` to start the app.
