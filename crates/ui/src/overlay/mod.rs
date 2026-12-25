//! Dialog and sheet stacking, dismissal, focus restoration and exit animations.
//! The window owns the lifetime of the stack. Only dialogs stay visible during an exit animation.

mod layers;
pub(crate) mod popup;
mod view;

pub(crate) use layers::WindowLayers;
pub use layers::clear_overlays;
pub use view::modal_layers;

use std::any::Any;
use std::rc::Rc;

use gpui::*;

use crate::{AlertDialog, Button, ButtonVariants as _, Dialog, IconName, Sheet, Sizable as _, close_sheet, tr};

/// Modal breakpoints use the whole window, including any sidebar.
pub(super) fn narrow_window(window: &Window) -> bool {
    window.viewport_size().width < rems(40.).to_pixels(window.rem_size())
}

/// Resolve percentage widths once, on the outer container that positions the panel.
pub(super) fn move_width(from: &mut StyleRefinement, to: &mut StyleRefinement) {
    to.size.width = from.size.width.take();
    to.min_size.width = from.min_size.width.take();
    to.max_size.width = from.max_size.width.take();
}

/// Rebuild the content each frame so open layers follow changes to application state.
type Writes<T> = Rc<dyn Fn(T, &mut Window, &mut App) -> T>;
type OnClose = Box<dyn FnOnce(&mut Window, &mut App)>;
type OnCancel = Rc<dyn Fn(OverlayId, &mut Window, &mut App)>;

#[derive(Clone)]
enum Writer {
    Dialog(Writes<Dialog>),
    Alert(Writes<AlertDialog>),
    Sheet(Writes<Sheet>),
}

/// One presentation with cancellation and close handlers set before the first render.
#[must_use = "call open to show the overlay"]
pub struct Overlay {
    writer: Writer,
    on_cancel: Option<OnCancel>,
    on_close: Option<OnClose>,
}

impl Overlay {
    fn new(writer: Writer) -> Self {
        Self {
            writer,
            on_cancel: None,
            on_close: None,
        }
    }

    /// Prepare a dialog whose content is rebuilt on each render.
    pub fn dialog(render: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static) -> Self {
        Self::new(Writer::Dialog(Rc::new(render)))
    }

    /// Prepare a confirmation dialog.
    pub fn alert_dialog(render: impl Fn(AlertDialog, &mut Window, &mut App) -> AlertDialog + 'static) -> Self {
        Self::new(Writer::Alert(Rc::new(render)))
    }

    /// Prepare a side sheet.
    pub fn sheet(render: impl Fn(Sheet, &mut Window, &mut App) -> Sheet + 'static) -> Self {
        Self::new(Writer::Sheet(Rc::new(render)))
    }

    /// Intercept a user dismissal. Check the current form and call `id.close` now or after confirmation.
    pub fn on_cancel(mut self, f: impl Fn(OverlayId, &mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }

    /// Run once after the closing update, including a programmatic close or sheet replacement.
    /// Discarding the whole screen with `clear_overlays` drops its callbacks.
    pub fn on_close(mut self, f: impl FnOnce(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Box::new(f));
        self
    }

    /// Present this layer in the window and return its identity.
    pub fn open(self, window: &mut Window, cx: &mut App) -> OverlayId {
        open(window, cx, None, |_, _, _| self)
    }
}

/// A dialog keeps its content for the exit animation. A sheet leaves the stack on close.
struct Layer {
    id: usize,
    owner: Option<EntityId>,
    overlay: Overlay,
    focus: FocusHandle,
    back: Option<WeakFocusHandle>,
    /// A closing layer is painted but cannot receive input or be dismissed twice.
    closing: bool,
    /// Only the first frame may move focus to the initial control.
    unseen: bool,
}

/// Focus handles, animations and dismiss callbacks belong to the window that opened them.
#[derive(Default)]
struct ModalStack {
    sheet: Option<Layer>,
    dialogs: Vec<Layer>,
    /// Discard deferred close callbacks when navigation drops this stack.
    lifetime: Rc<()>,
    /// A closing layer relinquishes keyboard input now. Its successor inherits the return target.
    restore_focus: Option<(usize, WeakFocusHandle)>,
}

impl ModalStack {
    fn get<'a>(window: &Window, cx: &'a App) -> Option<&'a Self> {
        Some(&WindowLayers::get(window, cx)?.modals)
    }

    fn get_mut<'a>(window: &Window, cx: &'a mut App) -> Option<&'a mut Self> {
        Some(&mut WindowLayers::get_mut(window, cx)?.modals)
    }

    fn top(&self) -> Option<&Layer> {
        self.dialogs.iter().rev().chain(&self.sheet).find(|l| !l.closing)
    }
}

pub(crate) fn focus_scope(window: &Window, cx: &App) -> Option<FocusHandle> {
    ModalStack::get(window, cx)?.top().map(|layer| layer.focus.clone())
}

pub(super) fn active_dialog(window: &Window, cx: &App) -> Option<usize> {
    ModalStack::get(window, cx)?
        .dialogs
        .iter()
        .rfind(|layer| !layer.closing)
        .map(|layer| layer.id)
}

pub(super) fn active_sheet(window: &Window, cx: &App) -> Option<usize> {
    ModalStack::get(window, cx)?
        .sheet
        .as_ref()
        .filter(|l| !l.closing)
        .map(|l| l.id)
}

pub(crate) fn dismiss(id: usize, window: &mut Window, cx: &mut App) {
    let Some(top) = ModalStack::get(window, cx).and_then(ModalStack::top) else {
        return;
    };
    if top.id != id {
        return;
    }
    if let Some(cancel) = top.overlay.on_cancel.clone() {
        window.defer(cx, move |window, cx| {
            if ModalStack::get(window, cx)
                .and_then(ModalStack::top)
                .is_some_and(|l| l.id == id)
            {
                cancel(OverlayId(id), window, cx);
            }
        });
    } else {
        close(id, window, cx);
    }
}

/// A stable reference to one dialog, alert or sheet, including when another dialog is open above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayId(usize);

impl OverlayId {
    /// Request cancellation of this layer if it is still on top.
    pub fn dismiss(self, window: &mut Window, cx: &mut App) {
        dismiss(self.0, window, cx);
    }

    /// Commit a close after confirmation or a successful submission.
    pub fn close(self, window: &mut Window, cx: &mut App) {
        close(self.0, window, cx);
    }

    /// Actions dispatched by a command must see the return target before the exit animation ends.
    pub(super) fn close_for_action(self, window: &mut Window, cx: &mut App) -> bool {
        if active_dialog(window, cx) != Some(self.0) {
            return false;
        }
        self.close(window, cx);
        restore_focus(self.0, window, cx);
        true
    }
}

/// A persistent dialog owner can only be mounted once per window.
pub(super) fn open(
    window: &mut Window,
    cx: &mut App,
    owner: Option<EntityId>,
    build: impl FnOnce(OverlayId, &mut Window, &mut App) -> Overlay,
) -> OverlayId {
    if let Some(owner) = owner
        && let Some(stack) = ModalStack::get_mut(window, cx)
        && let Some(index) = stack.dialogs.iter().position(|l| l.owner == Some(owner))
    {
        let previous = &stack.dialogs[index];
        if !previous.closing {
            return OverlayId(previous.id);
        }
        // A quick reopen must not paint two copies of the same editor and focus handle.
        // The new layer inherits the pending return target below.
        stack.dialogs.remove(index);
    }
    let id = WindowLayers::next_modal(cx);
    let overlay = build(OverlayId(id), window, cx);
    let sheet = matches!(overlay.writer, Writer::Sheet(_));
    if sheet {
        close_sheet(window, cx);
    }
    let focus = cx.focus_handle();
    let back = window.focused(cx).map(|f| f.downgrade());
    let layers = &mut WindowLayers::for_window(window, cx).modals;
    // Inserting a sheet below a dialog changes only where that dialog returns focus.
    let (back, topmost) = if sheet && let Some(above) = layers.dialogs.iter_mut().find(|l| !l.closing) {
        (above.back.replace(focus.downgrade()), false)
    } else {
        let pending = layers.restore_focus.take();
        (back.or_else(|| pending.map(|(_, focus)| focus)), true)
    };
    let layer = Layer {
        id,
        owner,
        overlay,
        focus: focus.clone(),
        back,
        closing: false,
        unseen: true,
    };
    if sheet {
        layers.sheet = Some(layer);
    } else {
        layers.dialogs.push(layer);
    }
    if topmost {
        focus.focus(window, cx);
    }
    window.refresh();
    OverlayId(id)
}

/// Stop input immediately. The owner may be closing its own sheet from inside an entity update.
pub(super) fn close(id: usize, window: &mut Window, cx: &mut App) {
    let focused = window.focused(cx);
    let Some(layers) = ModalStack::get_mut(window, cx) else {
        return;
    };
    let mut open = layers
        .sheet
        .iter_mut()
        .chain(layers.dialogs.iter_mut())
        .filter(|l| !l.closing);
    let Some(layer) = open.find(|l| l.id == id) else {
        return;
    };
    layer.closing = true;
    let on_close = layer
        .overlay
        .on_close
        .take()
        .map(|f| (Rc::downgrade(&layers.lifetime), f));
    let sheet = matches!(layer.overlay.writer, Writer::Sheet(_));
    let unseen = layer.unseen;
    let blur = if let Some(above) = open.next() {
        // A covered form can finish saving while the user is working in another dialog.
        above.back = layer.back.take();
        false
    } else if focused
        .as_ref()
        .is_none_or(|f| f == &layer.focus || layer.focus.contains(f, window))
    {
        layers.restore_focus = layer.back.take().map(|back| (id, back));
        true
    } else {
        false
    };
    if sheet {
        // Drop the builder immediately. A close handler can now release the form
        // without a later frame trying to read it. Keep focus restoration deferred
        // so a replacement layer can inherit the original return target.
        layers.sheet = None;
    }
    if blur {
        window.blur(cx);
    }
    if sheet || unseen {
        window.defer(cx, move |window, cx| forget(id, window, cx));
    }
    if let Some((lifetime, on_close)) = on_close {
        window.defer(cx, move |window, cx| {
            if lifetime.upgrade().is_some() {
                on_close(window, cx);
            }
        });
    }
    window.refresh();
}

/// Only the exit that still owns the return target can restore focus.
fn forget(id: usize, window: &mut Window, cx: &mut App) {
    let Some(layers) = ModalStack::get_mut(window, cx) else {
        return;
    };
    // Sheets are detached synchronously in close. Only dialogs remain during exit.
    layers.dialogs.retain(|l| l.id != id);
    restore_focus(id, window, cx);
}

fn restore_focus(id: usize, window: &mut Window, cx: &mut App) {
    let Some(layers) = ModalStack::get_mut(window, cx) else {
        return;
    };
    if let Some((_, target)) = layers.restore_focus.take_if(|(owner, _)| *owner == id)
        && let Some(back) = target.upgrade().or_else(|| layers.top().map(|l| l.focus.clone()))
        && window.focused(cx).is_none()
    {
        back.focus(window, cx);
    }
}

/// Use the same icon button in dialogs and sheets.
pub(crate) fn close_mark(id: usize, inset: Pixels) -> Button {
    Button::new(("dialog-x", id))
        .ghost()
        .small()
        .absolute()
        .top(inset)
        .right(inset)
        .accessibility_label(tr("common.close"))
        .icon(IconName::X)
        .on_click(move |_, window, cx| dismiss(id, window, cx))
}

/// Extract an accessible name from a plain text title.
pub(crate) fn plain_text(title: &dyn Any) -> Option<SharedString> {
    title
        .downcast_ref::<SharedString>()
        .cloned()
        .or_else(|| {
            title
                .downcast_ref::<&'static str>()
                .map(|s| SharedString::new_static(s))
        })
        .or_else(|| title.downcast_ref::<String>().map(|s| s.clone().into()))
}

#[cfg(test)]
mod tests;
