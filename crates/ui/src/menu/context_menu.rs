use crate::ActiveTheme as _;
use std::{cell::Cell, rc::Rc};

use gpui::*;

use super::{MenuBuilder, PopupMenu, Presentation, ShowContextMenu};
use crate::overlay::RootLayers;

/// A single context menu per window, anchored at the pointer or keyboard target.
pub(crate) struct OpenContextMenu {
    at: Point<Pixels>,
    // A row is highlighted exactly while its menu occupies this window's slot.
    source: Option<(EntityId, SharedString)>,
    menu: Entity<PopupMenu>,
    _dismissed: Subscription,
}

/// Keyboard invocation starts on an enabled item. Pointer invocation waits for a hit.
#[derive(Clone, Copy)]
pub(crate) enum MenuOrigin {
    Pointer(Point<Pixels>),
    Keyboard(Point<Pixels>),
}

/// Identify the row that owns this window's menu, if it belongs to this tree.
pub(crate) fn context_menu_source(owner: EntityId, window: &Window, cx: &App) -> Option<SharedString> {
    let (source, id) = RootLayers::get(window, cx)?.menu.as_ref()?.source.as_ref()?;
    (*source == owner).then(|| id.clone())
}

/// Show a context menu at a position in window coordinates.
/// Passing the active menu again moves it. Build a fresh menu after dismissal.
pub fn open_context_menu(at: Point<Pixels>, menu: Entity<PopupMenu>, window: &mut Window, cx: &mut App) {
    open_context_menu_for(MenuOrigin::Pointer(at), menu, None, window, cx);
}

pub(crate) fn open_context_menu_for(
    origin: MenuOrigin,
    menu: Entity<PopupMenu>,
    source: Option<(EntityId, SharedString)>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if menu.read(cx).is_empty() || menu.read(cx).state().is_dismissed() {
        return false;
    }
    let (MenuOrigin::Pointer(at) | MenuOrigin::Keyboard(at)) = origin;
    if let Some(open) = RootLayers::get_mut(window, cx).and_then(|layers| layers.menu.as_mut()) {
        if open.menu == menu {
            open.at = at;
            open.source = source;
            window.refresh();
            return true;
        }
        // Restore the original target before the replacement captures focus.
        let previous = open.menu.clone();
        previous.update(cx, |m, cx| m.dismiss(window, cx));
    }
    let restore = window.focused(cx);
    menu.update(cx, |m, cx| {
        m.presentation = Presentation::Context;
        if matches!(origin, MenuOrigin::Keyboard(_)) {
            m.step(treen_base::Step::First, cx);
        }
        m.state_mut().focus_from(restore.as_ref(), window, cx);
    });
    let dismissed = window.subscribe(&menu, cx, |source, _: &DismissEvent, window, cx| {
        let Some(layers) = RootLayers::get_mut(window, cx) else {
            return;
        };
        if layers.menu.as_ref().is_some_and(|open| open.menu == source) {
            layers.menu = None;
            window.refresh();
        }
    });
    RootLayers::for_window(window, cx).menu = Some(OpenContextMenu {
        at,
        source,
        menu,
        _dismissed: dismissed,
    });
    window.refresh();
    true
}

/// Render the active context menu above the window content.
pub fn context_menus(window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let open = RootLayers::get_mut(window, cx)?.menu.as_ref()?;
    let (at, menu) = (open.at, open.menu.clone());
    let room = window.viewport_size();
    let dismiss = menu.clone();
    let panel = div()
        .child(treen_base::dismiss_on_outside_press(None, move |window, cx| {
            dismiss.update(cx, |m, cx| m.dismiss(window, cx));
        }))
        .child(menu);
    Some(
        deferred(
            anchored().position(point(px(0.), px(0.))).child(
                div()
                    .w(room.width)
                    .h(room.height)
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .child(
                        anchored()
                            .position(at)
                            .snap_to_window_with_margin(cx.theme().space().s8)
                            .child(panel),
                    ),
            ),
        )
        .with_priority(treen_base::POPUP_PRIORITY)
        .into_any_element(),
    )
}

/// A context menu attached to a target or a container with focusable children.
pub trait ContextMenuExt: InteractiveElement + Sized {
    /// Open at the pointer on right click. Divs also open below the target
    /// on Shift+F10. An empty menu lets an ancestor handle the request.
    fn context_menu(self, f: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static) -> Self {
        right_click_menu(self, Rc::new(f))
    }
}

fn right_click_menu<T: InteractiveElement>(target: T, build: Rc<MenuBuilder>) -> T {
    target.on_mouse_down(MouseButton::Right, move |e, window, cx| {
        open_pointer_menu(e.position, build.as_ref(), window, cx);
    })
}

// A focused custom element can use its own pointer handler.
pub(crate) fn register_keyboard_menu(
    at: Point<Pixels>,
    window: &mut Window,
    build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
) {
    window.on_action(
        std::any::TypeId::of::<ShowContextMenu>(),
        move |_, phase, window, cx| {
            if phase.bubble() {
                open_keyboard_menu(at, &build, window, cx);
            }
        },
    );
}

pub(crate) fn open_pointer_menu(at: Point<Pixels>, build: &MenuBuilder, window: &mut Window, cx: &mut App) {
    let menu = PopupMenu::build(window, cx, build);
    if open_context_menu_for(MenuOrigin::Pointer(at), menu, None, window, cx) {
        cx.stop_propagation();
    }
}

fn open_keyboard_menu(at: Point<Pixels>, build: &MenuBuilder, window: &mut Window, cx: &mut App) {
    let menu = PopupMenu::build(window, cx, build);
    if !open_context_menu_for(MenuOrigin::Keyboard(at), menu, None, window, cx) {
        cx.propagate();
    }
}

// Keep the layout requirement local so custom leaf elements can still use the extension.
fn anchored_menu<T: InteractiveElement + ParentElement>(target: T, build: Rc<MenuBuilder>) -> T {
    let anchor = Rc::new(Cell::new(Point::default()));
    let measured = anchor.clone();
    right_click_menu(target, build.clone())
        .child(crate::layout::measure_bounds(move |bounds, _, _| {
            measured.set(bounds.bottom_left())
        }))
        .on_action(move |_: &ShowContextMenu, window, cx| {
            open_keyboard_menu(anchor.get(), build.as_ref(), window, cx);
        })
}

impl ContextMenuExt for Div {
    fn context_menu(self, f: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static) -> Self {
        anchored_menu(self, Rc::new(f))
    }
}

impl ContextMenuExt for Stateful<Div> {
    fn context_menu(self, f: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static) -> Self {
        anchored_menu(self, Rc::new(f))
    }
}
