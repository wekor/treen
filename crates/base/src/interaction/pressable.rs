//! Shared pointer, keyboard and accessibility activation for focusable controls.

use gpui::*;
use std::{cell::Cell, rc::Rc};

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type ApplyTooltip = Box<dyn FnOnce(Stateful<Div>, Option<FocusHandle>) -> Stateful<Div>>;

/// Ordered activation handlers for a view that builds its pressable at render time.
#[derive(Default)]
pub struct ClickHandlers(Option<OnClick>);

impl ClickHandlers {
    /// Whether the view can render as a passive container.
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// Append a listener without allocating a collection for the common single action.
    pub fn push(&mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) {
        self.0 = Some(match self.0.take() {
            None => Rc::new(handler),
            Some(previous) => Rc::new(move |event, window, cx| {
                previous(event, window, cx);
                handler(event, window, cx);
            }),
        });
    }
}

/// A focusable action. GPUI pairs keyboard presses and releases with the same
/// focus generation, so every input method uses the same click listener.
/// Click handlers run in registration order, including any control-provided behavior.
#[derive(IntoElement)]
#[must_use]
pub struct Pressable {
    id: ElementId,
    root: Stateful<Div>,
    focus: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    disabled: bool,
    clicks: ClickHandlers,
    tooltip: Option<ApplyTooltip>,
    container: bool,
    stop_click_propagation: bool,
}

impl Pressable {
    /// Create a button with an ID unique among siblings.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            root: div().id(id.clone()).role(Role::Button),
            id,
            focus: None,
            tab_index: 0,
            tab_stop: true,
            disabled: false,
            clicks: ClickHandlers::default(),
            tooltip: None,
            container: false,
            stop_click_propagation: false,
        }
    }

    /// Cancel a pending press and skip this control during keyboard traversal while disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether activation and keyboard traversal are disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Create a clickable surface with independently actionable children.
    /// Nested controls claim the primary press with `window.prevent_default()`.
    /// Screen readers activate the surface directly, even if a control covers its center.
    pub fn container(id: impl Into<ElementId>, clicks: ClickHandlers) -> Self {
        // GPUI arms a click on mouse down. Listen behind the children so their
        // press is handled before it reaches the container's own click listener.
        let guard = div().absolute().inset_0().on_mouse_down(MouseButton::Left, |_, w, cx| {
            if w.default_prevented() {
                cx.stop_propagation();
            }
        });
        Self {
            clicks,
            container: true,
            ..Self::new(id)
        }
        .child(guard)
    }

    /// Consume the primary press and activation so a containing row cannot also activate.
    /// A control without a listener stays passive.
    pub fn stop_click_propagation(mut self) -> Self {
        self.stop_click_propagation = true;
        self
    }

    /// Supply a name for assistive technology, including for icon-only actions.
    pub fn accessibility_label(self, label: impl Into<SharedString>) -> Self {
        self.aria_label(label)
    }

    /// Rebuild a visible keyboard hint when its content key changes, for example
    /// when a copy button switches from an instruction to a confirmation.
    pub fn tooltip_with_key(
        mut self,
        key: impl Into<ElementId>,
        build: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
    ) -> Self {
        let key = key.into();
        self.tooltip = Some(Box::new(move |root, focus| match focus {
            Some(focus) => root.child(focus_tooltip(key, focus, build)),
            None => root.tooltip(build),
        }));
        self
    }

    /// Reuse the same focus target when drawing the ring on an inner indicator.
    pub fn focus_handle(&mut self, window: &mut Window, cx: &mut App) -> &FocusHandle {
        self.focus.get_or_insert_with(|| stored_focus(&self.id, window, cx))
    }
}

// Focus identity lives as long as the element. GPUI already tracks focus changes,
// so the handle itself needs neither an entity nor an observer.
pub(crate) fn stored_focus(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    struct ControlFocus(FocusHandle);

    window.with_global_id(id.clone(), |id, window| {
        window.with_element_state(id, |previous: Option<ControlFocus>, _| {
            let focus = previous.unwrap_or_else(|| ControlFocus(cx.focus_handle()));
            (focus.0.clone(), focus)
        })
    })
}

impl Styled for Pressable {
    fn style(&mut self) -> &mut StyleRefinement {
        self.root.style()
    }
}

impl ParentElement for Pressable {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.root.extend(children);
    }
}

impl InteractiveElement for Pressable {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.root.interactivity()
    }

    fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }

    // GPUI reads traversal settings from the tracked handle. Setting them on
    // the div would also create a second focus target when we disable it.
    fn tab_index(mut self, index: isize) -> Self {
        self.tab_index = index;
        self.tab_stop = true;
        self
    }

    fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }
}

impl StatefulInteractiveElement for Pressable {
    fn tooltip(self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.tooltip_with_key("focus-tooltip", build)
    }

    fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        // Defer registration until render so a later disabled(true) blocks every handler.
        self.clicks.push(handler);
        self
    }
}

impl RenderOnce for Pressable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut focus = self.focus.unwrap_or_else(|| stored_focus(&self.id, window, cx));
        // A button can disable itself after activation. Keep its position in the
        // focus chain until Tab moves away, then skip it on subsequent visits.
        let mut root = self.root;
        if let Some(apply) = self.tooltip {
            let show = !self.disabled && focus.is_focused(window) && window.last_input_was_keyboard();
            root = apply(root, show.then(|| focus.clone()));
        }
        if !self.disabled || focus.is_focused(window) {
            focus = focus
                .tab_index(self.tab_index)
                .tab_stop(!self.disabled && self.tab_stop);
            root = root.track_focus(&focus);
        }
        if self.disabled {
            root = root.on_mouse_down(MouseButton::Left, super::block_primary_press);
        } else if let Some(click) = self.clicks.0 {
            if self.container && window.is_a11y_active() {
                root = accessible_container(root, click.clone());
            }
            root = if self.stop_click_propagation {
                // Stop the row from starting a click even if the pointer leaves before release.
                root.on_mouse_down(MouseButton::Left, focus_on_press(focus))
                    .on_click(move |event, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        click(event, window, cx);
                    })
            } else {
                root.on_click(move |event, window, cx| click(event, window, cx))
            };
        }
        super::control_root(root, self.disabled)
    }
}

// Only a keyboard-focused trigger owns this state. Leaving focus drops the
// subscription and the view, so a later visit starts a new presentation.
struct FocusTooltip {
    view: AnyView,
    dismissed: Rc<Cell<bool>>,
    _escape: Subscription,
}

impl FocusTooltip {
    fn new(view: AnyView, focus: FocusHandle, window: &Window, cx: &mut App) -> Self {
        let dismissed = Rc::new(Cell::new(false));
        let hidden = dismissed.clone();
        let owner = window.window_handle();
        // Escape must run before a surrounding dialog's action binding.
        let escape = cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            if key.key == "escape"
                && !key.modifiers.modified()
                && window.window_handle() == owner
                && focus.is_focused(window)
                && !hidden.replace(true)
            {
                cx.stop_propagation();
                window.refresh();
            }
        });
        Self {
            view,
            dismissed,
            _escape: escape,
        }
    }
}

fn focus_tooltip(
    key: ElementId,
    focus: FocusHandle,
    build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static,
) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            if !window.content_mask().bounds.intersects(&bounds) {
                return;
            }
            window.with_global_id(key, |id, window| {
                window.with_element_state(id, |previous: Option<FocusTooltip>, window| {
                    let state = previous.unwrap_or_else(|| FocusTooltip::new(build(window, cx), focus, window, cx));
                    if !state.dismissed.get() {
                        window.set_tooltip(AnyTooltip {
                            view: state.view.clone(),
                            mouse_position: bounds.bottom_center(),
                            check_visible_and_update: Rc::new(|_, _, _| true),
                        });
                    }
                    ((), state)
                });
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

// GPUI's fallback clicks the center, which may belong to a different control.
// Use a keyboard event so listeners can anchor popovers without simulating a pointer.
fn accessible_container(root: Stateful<Div>, click: OnClick) -> Stateful<Div> {
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let measured = bounds.clone();
    root.child(
        canvas(move |b, _, _| measured.set(b), |_, (), _, _| {})
            .absolute()
            .inset_0(),
    )
    .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
        let event = KeyboardClickEvent {
            button: KeyboardButton::Enter,
            bounds: bounds.get(),
        };
        click(&ClickEvent::Keyboard(event), window, cx);
    })
}

// Consuming a primary press also skips the div's default focus handler.
pub(crate) fn focus_on_press(focus: FocusHandle) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) {
    move |_, window, cx| {
        if !window.default_prevented() {
            window.focus(&focus, cx);
            window.prevent_default();
        }
        cx.stop_propagation();
    }
}
