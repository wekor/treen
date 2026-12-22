//! Dropdown and context menus share selection, keyboard handling and dismissal.
//! A command restores the previous focus before it runs so a dialog it opens can retain focus.

mod context_menu;
mod dropdown;
mod view;

pub(crate) use context_menu::ContextMenu;
pub use context_menu::{ContextMenuExt, context_menus, open_context_menu};
pub(super) use context_menu::{context_menu_source, open_context_menu_for};
pub use dropdown::{DropdownMenu, DropdownMenuPopover};

use std::rc::Rc;

use gpui::*;
use treen_base::{PopupAction, Step, Typeahead};

use crate::Icon;

const MIN_W: Pixels = px(128.);

actions!(
    menu,
    [
        /// Open the context menu for the focused item with Shift+F10.
        ShowContextMenu
    ]
);

/// A page can supply a context menu for the keyboard as well as the pointer.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("shift-f10", ShowContextMenu, None)]);
}

type OnClick = Box<dyn FnOnce(&ClickEvent, &mut Window, &mut App)>;

enum Command {
    Click(OnClick),
    Action(Box<dyn Action>),
}

type Draw = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type Build = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;

/// A command with a label or custom content and an optional leading icon.
pub struct PopupMenuItem {
    label: Option<SharedString>,
    name: Option<SharedString>,
    element: Option<Draw>,
    icon: Option<Icon>,
    disabled: bool,
    destructive: bool,
    command: Option<Command>,
}

impl PopupMenuItem {
    /// Create a menu item with the given label.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: Some(label.into()),
            name: None,
            element: None,
            icon: None,
            disabled: false,
            destructive: false,
            command: None,
        }
    }

    /// Render custom content in place of a text label.
    pub fn element<E: IntoElement>(f: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        Self {
            label: None,
            name: None,
            element: Some(Rc::new(move |window, cx| f(window, cx).into_any_element())),
            icon: None,
            disabled: false,
            destructive: false,
            command: None,
        }
    }

    /// The name of a custom item whose visible content is drawn by a closure.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.name = Some(label.into());
        self
    }

    /// Display an icon before the label. Unsized icons use the medium preset.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Prevent activation without removing the item.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Use the theme's destructive action colors.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// Handle activation after dismissal. Replaces any previous handler or action.
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.command = Some(Command::Click(Box::new(f)));
        self
    }

    /// Show the binding for the original focus and dispatch after restoring it.
    /// Replaces any previous handler or action.
    pub fn action(mut self, action: impl Action) -> Self {
        self.command = Some(Command::Action(Box::new(action)));
        self
    }
}

enum Entry {
    Item(Box<PopupMenuItem>),
    Separator,
}

/// Menu entries and their current keyboard or pointer selection.
pub struct PopupMenu {
    focus: FocusHandle,
    entries: Vec<Entry>,
    hovered: Option<usize>,
    typeahead: Typeahead,
    min_w: Pixels,
    max_h: Option<Pixels>,
    scroll: ScrollHandle,
    dismissed: bool,
    restore: Option<WeakFocusHandle>,
}

impl EventEmitter<DismissEvent> for PopupMenu {}

impl Focusable for PopupMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PopupMenu {
    /// Build a popup menu and populate its entries.
    pub fn build(
        window: &mut Window,
        cx: &mut App,
        f: impl FnOnce(Self, &mut Window, &mut Context<Self>) -> Self,
    ) -> Entity<Self> {
        cx.new(|cx| {
            let menu = Self {
                focus: cx.focus_handle(),
                entries: Vec::new(),
                hovered: None,
                typeahead: Typeahead::default(),
                min_w: MIN_W,
                max_h: None,
                scroll: ScrollHandle::new(),
                dismissed: false,
                restore: None,
            };
            let mut menu = f(menu, window, cx);
            if matches!(menu.entries.last(), Some(Entry::Separator)) {
                menu.entries.pop();
            }
            menu
        })
    }

    /// Append an item to the menu.
    pub fn item(mut self, item: PopupMenuItem) -> Self {
        self.entries.push(Entry::Item(Box::new(item)));
        self
    }

    /// Separate adjacent groups without leading, trailing or repeated dividers.
    pub fn separator(mut self) -> Self {
        if self.entries.last().is_some_and(|e| matches!(e, Entry::Item(_))) {
            self.entries.push(Entry::Separator);
        }
        self
    }

    /// Set the minimum width of the popup.
    pub fn min_width(mut self, width: impl Into<Pixels>) -> Self {
        self.min_w = width.into();
        self
    }

    /// Scroll menu items when the content exceeds this height.
    pub fn max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.max_h = Some(height.into());
        self
    }

    fn can(&self, ix: usize) -> bool {
        matches!(self.entries.get(ix), Some(Entry::Item(i)) if !i.disabled)
    }

    fn step(&mut self, step: Step, cx: &mut Context<Self>) {
        self.typeahead.clear();
        if let Some(index) = step.cycle(self.entries.len(), self.hovered, |i| self.can(i)) {
            self.highlight(index, cx);
        }
    }

    fn type_to_select(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.dismissed || !self.focus.is_focused(window) {
            return;
        }
        let label = |i: usize| match &self.entries[i] {
            Entry::Item(item) if !item.disabled => item.label.clone().or_else(|| item.name.clone()),
            _ => None,
        };
        if let Some(index) = self
            .typeahead
            .find(event, self.entries.len(), self.hovered, label, window, cx)
        {
            self.highlight(index, cx);
        }
    }

    fn highlight(&mut self, index: usize, cx: &mut Context<Self>) {
        self.hovered = Some(index);
        if self.max_h.is_some() {
            self.scroll.scroll_to_item(index);
        }
        cx.notify();
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dismissed {
            return;
        }
        self.dismissed = true;
        if self.focus.is_focused(window)
            && let Some(target) = self.restore.take().and_then(|weak| weak.upgrade())
        {
            target.focus(window, cx);
        }
        cx.emit(DismissEvent);
    }

    fn command(&mut self, action: &PopupAction, window: &mut Window, cx: &mut Context<Self>) {
        if self.dismissed {
            return;
        }
        match *action {
            PopupAction::Move(step) => self.step(step, cx),
            PopupAction::Confirm => {
                if let Some(index) = self.hovered {
                    self.run(index, &ClickEvent::default(), window, cx);
                }
            }
            PopupAction::Dismiss => self.dismiss(window, cx),
            PopupAction::Traverse { backwards } => {
                self.dismiss(window, cx);
                crate::surface::traverse(backwards, window, cx);
            }
            PopupAction::Open => cx.propagate(),
        }
    }

    /// Close the menu before invoking the action so the next surface can take focus.
    fn run(&mut self, ix: usize, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Entry::Item(item)) = self.entries.get_mut(ix) else {
            return;
        };
        if self.dismissed || item.disabled {
            return;
        }
        let command = item.command.take();
        self.dismiss(window, cx);
        match command {
            Some(Command::Click(f)) => f(event, window, cx),
            Some(Command::Action(action)) => window.dispatch_action(action, cx),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DropdownMenu, PopupMenu, PopupMenuItem};
    use crate::Button;
    use gpui::{ClickEvent, TestAppContext};
    use std::rc::Rc;

    #[test]
    fn dropdown_identity_follows_the_trigger() {
        let menu = |row: usize| Button::new(("actions", row)).dropdown_menu(|m, _, _| m).id;
        assert_ne!(menu(2), menu(52));
        assert_eq!(menu(52), menu(52));
    }

    #[test]
    fn menu_dimensions_use_the_last_configured_values() {
        use gpui::px;
        let mut app = TestAppContext::single();
        app.add_empty_window().update(|window, cx| {
            let menu = PopupMenu::build(window, cx, |m, _, _| {
                m.min_width(px(140.))
                    .min_width(px(180.))
                    .max_height(px(300.))
                    .max_height(px(240.))
            });
            assert_eq!(menu.read(cx).min_w, px(180.));
            assert_eq!(menu.read(cx).max_h, Some(px(240.)));
        });
    }

    #[test]
    fn horizontal_swipes_do_not_scroll_a_height_limited_menu() {
        use crate::tests::dispatch_swipe;
        use gpui::{HeadlessAppContext, NoopTextSystem, px, size};
        use std::sync::Arc;

        let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
        let handle = app
            .open_window(size(px(240.), px(320.)), |w, cx| {
                crate::surface::ensure_app(cx);
                PopupMenu::build(w, cx, |mut menu, _, _| {
                    for i in 0..16 {
                        menu = menu.item(PopupMenuItem::new(i.to_string()));
                    }
                    menu.max_height(px(120.))
                })
            })
            .unwrap();
        handle
            .update(&mut app, |menu, w, cx| {
                let scroll = menu.scroll.clone();
                assert!(scroll.max_offset().y > px(48.));
                let at = scroll.bounds().center();
                dispatch_swipe(at, -48., 0., w, cx);
                assert_eq!(scroll.offset().y, px(0.));
                dispatch_swipe(at, 0., -48., w, cx);
                assert_eq!(scroll.offset().y, px(-48.));
            })
            .unwrap();
    }

    #[test]
    fn menu_icon_defaults_to_one_rem_and_respects_explicit_sizes() {
        use crate::{Icon, IconName, Sizable as _};
        use gpui::{Context, Entity, InteractiveElement as _, IntoElement, Render, Window, div, px};

        struct Menu(Entity<PopupMenu>);

        impl Render for Menu {
            fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                window.set_rem_size(px(20.));
                self.0.clone()
            }
        }

        let mut app = crate::tests::themed_app();
        let (_, cx) = app.add_window_view(|window, cx| {
            Menu(PopupMenu::build(window, cx, |menu, _, _| {
                let item =
                    |name: &'static str| PopupMenuItem::element(move |_, _| div().debug_selector(|| name.into()));
                menu.item(item("default").icon(IconName::Check))
                    .item(item("custom").icon(Icon::new(IconName::Check).with_size(px(12.))))
            }))
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let mut start = |name| cx.debug_bounds(name).unwrap().left();
        assert_eq!(start("default") - start("custom"), px(8.));
    }

    #[test]
    fn only_the_innermost_nonempty_context_menu_opens_and_restores_focus() {
        use super::{ContextMenuExt, context_menus};
        use crate::tests::{accessibility_nodes, press, themed_app};
        use gpui::{
            Context, FocusHandle, InteractiveElement as _, IntoElement, Modifiers, MouseButton, ParentElement as _,
            Render, Styled as _, Window, div, point, px,
        };

        struct Host {
            sibling: FocusHandle,
            empty: bool,
        }
        impl Render for Host {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let empty = self.empty;
                let child =
                    div().size(px(80.)).context_menu(
                        move |m, _, _| {
                            if empty { m } else { m.item(PopupMenuItem::new("Inner")) }
                        },
                    );
                div()
                    .size_full()
                    .child(
                        div()
                            .size(px(160.))
                            .context_menu(|m, _, _| m.item(PopupMenuItem::new("Outer")))
                            .child(child),
                    )
                    .child(div().id("sibling").track_focus(&self.sibling).size(px(36.)))
                    .children(context_menus(window, cx))
            }
        }
        for (empty, expected) in [(false, "Inner"), (true, "Outer")] {
            let mut app = themed_app();
            app.update(|cx| cx.set_reduce_motion(true));
            let (host, cx) = app.add_window_view(|_, cx| Host {
                sibling: cx.focus_handle(),
                empty,
            });
            cx.simulate_accessibility_activation();
            let focus = cx.update(|w, cx| {
                let focus = host.read(cx).sibling.clone();
                focus.focus(w, cx);
                w.draw(cx).clear(cx);
                focus
            });
            let at = point(px(32.), px(32.));
            cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
            cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
            cx.update(|w, cx| {
                w.draw(cx).clear(cx);
                let nodes = accessibility_nodes(w);
                let items: Vec<_> = nodes
                    .values()
                    .filter(|n| n["aria"]["role"] == "MenuItem")
                    .map(|n| &n["aria"]["label"])
                    .collect();
                assert_eq!(items, [expected]);
            });
            press(cx, "escape");
            cx.update(|w, _| assert!(focus.is_focused(w)));
        }
    }

    #[test]
    fn shift_f10_opens_at_the_focused_target_and_enter_runs_the_first_available_item() {
        use super::{ContextMenuExt, context_menus};
        use crate::tests::{press, themed_app};
        use gpui::{
            Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
            Window, div, px,
        };
        use std::cell::Cell;

        fn attach<T: ContextMenuExt>(target: T, calls: Rc<Cell<usize>>) -> T {
            target.context_menu(move |m, _, _| {
                let calls = calls.clone();
                m.item(PopupMenuItem::new("Unavailable").disabled(true)).item(
                    PopupMenuItem::element(|_, _| div().size(px(12.)).debug_selector(|| "entry".into()))
                        .on_click(move |_, _, _| calls.set(calls.get() + 1)),
                )
            })
        }

        struct Host(FocusHandle, Rc<Cell<usize>>);
        impl Render for Host {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .size_full()
                    .child(attach(div().size(px(64.)), self.1.clone()).child(div().id("child").track_focus(&self.0)))
                    .children(context_menus(window, cx))
            }
        }
        let mut app = themed_app();
        app.update(|cx| cx.set_reduce_motion(true));
        let (view, cx) = app.add_window_view(|_, cx| Host(cx.focus_handle(), Rc::default()));
        cx.update(|w, cx| {
            let focus = view.read(cx).0.clone();
            focus.focus(w, cx);
            w.draw(cx).clear(cx);
        });
        press(cx, "shift-f10");
        cx.update(|w, cx| w.draw(cx).clear(cx));
        assert!(cx.debug_bounds("entry").is_some_and(|bounds| bounds.top() >= px(64.)));
        press(cx, "enter");
        cx.update(|w, cx| {
            assert_eq!(view.read(cx).1.get(), 1);
            assert!(view.read(cx).0.is_focused(w));
        });
    }

    #[test]
    fn menu_actions_use_the_target_binding_and_run_once_after_restoring_focus() {
        use super::{ContextMenuExt, context_menus};
        use crate::{
            Kbd,
            tests::{accessibility_nodes, press, themed_app},
        };
        use gpui::*;
        actions!(menu_test, [Inspect]);

        struct Host(FocusHandle, FocusHandle, usize);
        impl Render for Host {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .size_full()
                    .child(
                        div()
                            .id("editor")
                            .key_context("Editor")
                            .track_focus(&self.0)
                            .on_action(cx.listener(|host, _: &Inspect, window, _| {
                                assert!(host.0.is_focused(window));
                                host.2 += 1;
                            }))
                            .context_menu(|m, _, _| {
                                m.item(
                                    PopupMenuItem::new("Disabled")
                                        .disabled(true)
                                        .on_click(|_, _, _| panic!("disabled handler ran")),
                                )
                                .item(
                                    PopupMenuItem::new("Inspect")
                                        .on_click(|_, _, _| panic!("replaced handler ran"))
                                        .action(Inspect),
                                )
                            }),
                    )
                    .child(div().id("viewer").key_context("Viewer").track_focus(&self.1))
                    .children(context_menus(window, cx))
            }
        }
        let mut app = themed_app();
        let (host, cx) = app.add_window_view(|_, cx| Host(cx.focus_handle(), cx.focus_handle(), 0));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            cx.bind_keys([KeyBinding::new("i", Inspect, Some("Editor"))]);
            let editor = host.read(cx).0.clone();
            editor.focus(w, cx);
            w.draw(cx).clear(cx);
            assert_eq!(Kbd::shortcut_for(&Inspect, &editor, w, cx).as_deref(), Some("I"));
            assert!(Kbd::shortcut_for(&Inspect, &host.read(cx).1, w, cx).is_none());
            cx.bind_keys([KeyBinding::new("g i", Inspect, Some("Editor"))]);
            assert_eq!(Kbd::shortcut_for(&Inspect, &editor, w, cx).as_deref(), Some("G I"));
        });
        press(cx, "shift-f10");
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let item = nodes
                .values()
                .find(|n| n["aria"]["role"] == "MenuItem" && n["aria"]["label"] == "Inspect")
                .expect("Inspect menu item");
            assert_eq!(item["aria"]["keyboard_shortcut"], "G I");
        });
        press(cx, "enter");
        cx.update(|w, cx| {
            assert_eq!(host.read(cx).2, 1);
            cx.clear_key_bindings();
            assert!(Kbd::shortcut_for(&Inspect, &host.read(cx).0, w, cx).is_none());
        });
    }

    #[test]
    fn typing_skips_disabled_commands_and_cycles_without_activating_until_enter() {
        use crate::tests::{press, themed_app};
        use gpui::{Context, Entity, IntoElement, Render, Window, div};
        use std::{cell::Cell, time::Duration};

        struct Host(Entity<PopupMenu>);
        impl Render for Host {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                self.0.clone()
            }
        }

        let mut app = themed_app();
        let hits = Rc::new(Cell::new(0));
        let count = hits.clone();
        let (host, cx) = app.add_window_view(|w, cx| {
            Host(PopupMenu::build(w, cx, |m, _, _| {
                m.item(PopupMenuItem::new("Build").disabled(true))
                    .separator()
                    .item(PopupMenuItem::new("Back"))
                    .item(
                        PopupMenuItem::element(|_, _| div())
                            .accessibility_label("Browse")
                            .on_click(move |_, _, _| count.set(count.get() + 1)),
                    )
                    .item(PopupMenuItem::new("Rename"))
                    .item(PopupMenuItem::new("  ändern"))
            }))
        });
        let menu = cx.update(|w, cx| {
            let menu = host.read(cx).0.clone();
            menu.read(cx).focus.clone().focus(w, cx);
            w.draw(cx).clear(cx);
            menu
        });
        for (key, expected) in [
            ("ctrl-b", None),
            ("alt-b", None),
            ("fn-b", None),
            ("cmd-shift-b", None),
            ("shift-b", Some(2)),
            ("b", Some(3)),
            ("b", Some(2)),
            ("r", Some(3)),
        ] {
            press(cx, key);
            cx.update(|_, cx| assert_eq!(menu.read(cx).hovered, expected, "{key}"));
        }
        cx.executor().advance_clock(Duration::from_millis(500));
        press(cx, "r");
        cx.update(|_, cx| assert_eq!(menu.read(cx).hovered, Some(4)));
        let mut keystroke = gpui::Keystroke::parse("q").unwrap();
        keystroke.key_char = Some("Ä".into());
        cx.simulate_event(gpui::KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        });
        cx.update(|_, cx| assert_eq!(menu.read(cx).hovered, Some(5)));
        press(cx, "b");
        cx.update(|_, cx| assert_eq!(menu.read(cx).hovered, Some(2)));
        press(cx, "r");
        assert_eq!(hits.get(), 0);
        press(cx, "enter");
        assert_eq!(hits.get(), 1);
    }

    #[test]
    fn a_click_after_keyboard_confirmation_cannot_repeat_the_action() {
        let mut app = TestAppContext::single();
        app.add_empty_window().update(|window, cx| {
            let actions = Rc::new(std::cell::Cell::new(0));
            let count = actions.clone();
            let menu = PopupMenu::build(window, cx, |m, _, _| {
                m.item(PopupMenuItem::new("One").on_click(move |_, _, _| count.set(count.get() + 1)))
            });
            menu.update(cx, |m, cx| {
                m.run(0, &ClickEvent::default(), window, cx);
                m.run(0, &ClickEvent::default(), window, cx);
            });
            assert_eq!(actions.get(), 1);
        });
    }
}
