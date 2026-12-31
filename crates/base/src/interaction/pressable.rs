//! Shared pointer, keyboard and accessibility activation for focusable controls.

use gpui::*;
use std::{cell::Cell, rc::Rc};

use super::{
    control::{Control, PointerTooltip},
    tooltip::{CustomHint, PointerSource, TooltipBuilder},
    tooltip_group::{Content, TooltipGroup, Trigger},
};

enum Hint {
    Custom(TooltipBuilder),
    Text(TooltipGroup, SharedString),
}

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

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
    pub(super) root: Stateful<Div>,
    focus: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    disabled: bool,
    clicks: ClickHandlers,
    tooltip: Option<Hint>,
    placement: Option<Anchor>,
    delay: Option<std::time::Duration>,
    container: bool,
    stop_click_propagation: bool,
}

impl Pressable {
    /// Create a button with an ID unique among siblings.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self::with_clicks(id, ClickHandlers::default())
    }

    /// Build an action from handlers collected before its ID was known.
    pub fn with_clicks(id: impl Into<ElementId>, clicks: ClickHandlers) -> Self {
        Self {
            root: div().id(id).role(Role::Button),
            focus: None,
            tab_index: 0,
            tab_stop: true,
            disabled: false,
            clicks,
            tooltip: None,
            placement: None,
            delay: None,
            container: false,
            stop_click_propagation: false,
        }
    }

    /// Keep keyboard focus in the current field when pressing an action button.
    /// Claim the primary press before a parent starts a click. Other buttons can
    /// still reach a context menu or a middle-click handler.
    pub fn preserve_focus_on_press(self) -> Self {
        self.on_any_mouse_down(|event, window, cx| {
            window.prevent_default();
            if event.button == MouseButton::Left {
                cx.stop_propagation();
            }
        })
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
        Self {
            container: true,
            ..Self::with_clicks(id, clicks)
        }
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

    /// Rebuild a visible keyboard or Treen pointer hint when its content key changes, for example
    /// when a copy button switches from an instruction to a confirmation.
    pub fn tooltip_with_key(
        mut self,
        key: impl Into<ElementId>,
        build: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
    ) -> Self {
        self.tooltip = Some(Hint::Custom(Box::new(CustomHint { key: key.into(), build })));
        self
    }

    /// Choose the preferred edge for a text or custom hint in a Treen window.
    pub fn tooltip_placement(mut self, placement: Anchor) -> Self {
        self.placement = Some(placement);
        self
    }

    /// Share pointer timing with other text hints in the same window.
    /// An explicit [`Self::tooltip_placement`] overrides the suggested placement.
    pub fn pointer_hint(mut self, group: &TooltipGroup, text: SharedString, placement: Anchor) -> Self {
        self.tooltip = Some(Hint::Text(group.clone(), text));
        self.placement.get_or_insert(placement);
        self
    }

    /// Reuse the same focus target when drawing the ring on an inner indicator.
    pub fn focus_handle(&mut self, window: &mut Window, cx: &mut App) -> &FocusHandle {
        self.focus.get_or_insert_with(|| {
            let id = self.root.interactivity().element_id.as_ref().expect("pressable ID");
            stored_focus(id, window, cx)
        })
    }
}

// Focus identity lives as long as the element. GPUI already tracks focus changes,
// so the handle itself needs neither an entity nor an observer.
pub(crate) fn stored_focus(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window.with_global_id(id.clone(), |id, window| focus_for_id(id, window, cx))
}

fn focus_for_id(id: &GlobalElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    struct ControlFocus(FocusHandle);

    window.with_element_state(id, |previous: Option<ControlFocus>, _| {
        let focus = previous.unwrap_or_else(|| ControlFocus(cx.focus_handle()));
        (focus.0.clone(), focus)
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

    fn tooltip_show_delay(mut self, delay: std::time::Duration) -> Self {
        self.delay = Some(delay);
        self.root = self.root.tooltip_show_delay(delay);
        self
    }

    fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        // Defer registration until render so a later disabled(true) blocks every handler.
        self.clicks.push(handler);
        self
    }
}

impl RenderOnce for Pressable {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        Control::pressable(self)
    }
}

impl Pressable {
    pub(super) fn bind(
        self,
        id: &GlobalElementId,
        window: &mut Window,
        cx: &mut App,
    ) -> (Stateful<Div>, Option<PointerTooltip>) {
        let mut focus = self.focus.unwrap_or_else(|| focus_for_id(id, window, cx));
        // A button can disable itself after activation. Keep its position in the
        // focus chain until Tab moves away, then skip it on subsequent visits.
        let mut root = self.root;
        let shared = |group, content| {
            PointerTooltip::Shared(Rc::new(Trigger {
                group,
                content,
                placement: self.placement.unwrap_or(Anchor::TopCenter),
                focus: focus.downgrade(),
                delay: self.delay,
            }))
        };
        let tooltip = match self.tooltip {
            Some(Hint::Custom(hint))
                if !self.disabled && window.last_input_was_keyboard() && focus.is_focused(window) =>
            {
                root = root.child(focus_tooltip(hint, focus.clone()));
                None
            }
            Some(Hint::Custom(hint)) => {
                if let Some(group) = TooltipGroup::mounted(id, window) {
                    Some(shared(group, Content::Custom(hint)))
                } else {
                    let source = PointerSource::stored(id, window);
                    let trigger = source.clone();
                    root = root.tooltip(move |w, cx| trigger.wrap((hint.build)(w, cx), cx));
                    Some(PointerTooltip::Standalone(source))
                }
            }
            Some(Hint::Text(group, text)) => Some(shared(group, Content::Text(text))),
            None => None,
        };
        if !self.disabled || focus.is_focused(window) {
            focus = focus
                .tab_index(self.tab_index)
                .tab_stop(!self.disabled && self.tab_stop);
            root = root.track_focus(&focus);
        }
        if self.disabled {
            root = root.on_mouse_down(MouseButton::Left, super::block_primary_press);
        } else if let Some(click) = self.clicks.0 {
            let container = self.container.then_some(id);
            root = if self.stop_click_propagation {
                let root = root.on_mouse_down(MouseButton::Left, focus_on_press(focus));
                bind_click(root, container, window, move |event, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    click(event, window, cx);
                })
            } else {
                bind_click(root, container, window, move |event, window, cx| {
                    click(event, window, cx)
                })
            };
        }
        (root, tooltip)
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

fn focus_tooltip(hint: TooltipBuilder, focus: FocusHandle) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            if !window.content_mask().bounds.intersects(&bounds) {
                return;
            }
            window.with_global_id(hint.key.clone(), |id, window| {
                window.with_element_state(id, |previous: Option<FocusTooltip>, window| {
                    let state =
                        previous.unwrap_or_else(|| FocusTooltip::new((hint.build)(window, cx), focus, window, cx));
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

fn bind_click(
    mut root: Stateful<Div>,
    container: Option<&GlobalElementId>,
    window: &mut Window,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + Clone + 'static,
) -> Stateful<Div> {
    let Some(id) = container else {
        return root.on_click(click);
    };
    if window.is_a11y_active() {
        // GPUI's fallback clicks the center, which may belong to a different control.
        let activate = click.clone();
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let measured = bounds.clone();
        root = root
            .child(
                canvas(move |b, _, _| measured.set(b), |_, (), _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                let event = KeyboardClickEvent {
                    button: KeyboardButton::Enter,
                    bounds: bounds.get(),
                };
                activate(&ClickEvent::Keyboard(event), window, cx);
            });
    }
    let press = ChildPress::stored(id, window);
    press.on_click(press.bind(root), click)
}

// Custom children can prevent the default action without stopping propagation.
// GPUI has already armed the row by the time its parent sees the press. Remember
// that decision across redraws with one flag shared by the entire container.
#[derive(Clone, Default)]
pub(crate) struct ChildPress(Rc<Cell<bool>>);

impl ChildPress {
    fn stored(id: &GlobalElementId, window: &mut Window) -> Self {
        window.with_element_state(id, |previous: Option<Self>, _| {
            let press = previous.unwrap_or_default();
            (press.clone(), press)
        })
    }

    pub(crate) fn bind(&self, root: Stateful<Div>) -> Stateful<Div> {
        let claimed = self.0.clone();
        root.on_mouse_down(MouseButton::Left, move |_, window, cx| {
            claimed.set(window.default_prevented());
            if claimed.get() {
                cx.stop_propagation();
            }
        })
    }

    pub(crate) fn on_click(
        &self,
        target: Stateful<Div>,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let press = self.clone();
        target.on_click(move |event, window, cx| {
            if !press.claimed(event) {
                click(event, window, cx);
            }
        })
    }

    pub(crate) fn claimed(&self, event: &ClickEvent) -> bool {
        matches!(event, ClickEvent::Mouse(_)) && self.0.get()
    }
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
