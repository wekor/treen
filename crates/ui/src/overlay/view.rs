use gpui::prelude::FluentBuilder as _;
use gpui::*;
use treen_base::{Modal, Transition, focus_within, input::TextSelection};

use super::{ModalStack, Writer, dismiss, forget};
use crate::{ActiveTheme as _, AlertDialog, Dialog, Sheet, alert_dialog, dialog, sheet};

// GPUI runs deferred prepaint and paint in priority order. Keep notifications
// above the modal stack and its popups, even for hosts mounting layers manually.
const MODAL_PRIORITY: usize = 10;
const NOTIFICATION_PRIORITY: usize = usize::MAX;

// Dialogs settle vertically while sheets slide in from their attached edge.
const SETTLE: Pixels = px(4.);

/// Move focus to the first control after mounting the layer.
fn focus_first(layer: FocusHandle, window: &mut Window, cx: &mut App) {
    window.defer(cx, move |window, cx| {
        if !layer.is_focused(window) {
            return;
        }
        focus_within(&layer, false, window, cx);
    });
}

/// Snapshot the stack before calling builders, which may open or close layers.
struct Shown {
    id: usize,
    focus: FocusHandle,
    writer: Writer,
    closing: bool,
    unseen: bool,
}

/// Reverse from the visible position on early dismissal. A layer can close only once.
fn progress(layer: &Shown, window: &mut Window, cx: &mut App) -> f32 {
    let motion = cx.theme().motion_tokens();
    let timing: Transition = if matches!(layer.writer, Writer::Sheet(_)) {
        Transition::new(motion.duration_panel).with_easing(ease_in_out)
    } else {
        Transition::new(motion.duration_popup).with_easing(motion.easing_out)
    };
    timing
        .visibility(
            ("layer-motion", layer.id),
            !layer.closing,
            |time, from| time.mul_f32(from),
            window,
            cx,
        )
        .0
}

/// Draw sheets below dialogs and keep closing dialogs visible until their exit completes.
pub fn modal_layers(window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let Some(layers) = ModalStack::get_mut(window, cx) else {
        return Vec::new();
    };
    let shown: Vec<Shown> = layers
        .sheet
        .iter_mut()
        .chain(layers.dialogs.iter_mut())
        .map(|l| Shown {
            id: l.id,
            focus: l.scope.handle.clone(),
            writer: l.overlay.writer.clone(),
            closing: l.closing,
            unseen: std::mem::take(&mut l.unseen),
        })
        .collect();
    let top = shown.iter().rposition(|l| !l.closing);
    let mut drawn = Vec::with_capacity(shown.len());
    for (i, l) in shown.into_iter().enumerate() {
        if l.unseen && top == Some(i) {
            focus_first(l.focus.clone(), window, cx);
        }
        let shown = progress(&l, window, cx);
        if l.closing && shown <= 0. {
            let id = l.id;
            window.defer(cx, move |window, cx| forget(id, window, cx));
            continue;
        }
        drawn.push(layer(i, top == Some(i), l, shown, window, cx));
    }
    drawn
}

/// During exit the panel stays visible behind a pointer shield.
fn layer(index: usize, topmost: bool, l: Shown, shown: f32, window: &mut Window, cx: &mut App) -> AnyElement {
    let Shown {
        id,
        focus,
        writer,
        closing,
        ..
    } = l;
    let backdrop = div().size_full().bg(Hsla::black().opacity(0.1)).opacity(shown);
    let alert = matches!(writer, Writer::Alert(_));
    let settle = |panel: Div| {
        crate::animation::fade_slide(-SETTLE)(panel, shown)
            .when(!closing, |panel| panel.occlude())
            .into_any_element()
    };
    let (panel, name, backdrop_closes, sheet) = match writer {
        Writer::Dialog(write) => {
            let mut d = write(Dialog::new(), window, cx);
            let (name, closes) = (d.title.name.take(), d.overlay_closable);
            (settle(dialog::draw(d, id, window, cx)), name, closes, false)
        }
        Writer::Alert(write) => {
            let a = write(AlertDialog::new(), window, cx);
            let name = a.title.clone();
            (settle(alert_dialog::draw(a, id, window, cx)), name, false, false)
        }
        Writer::Sheet(write) => {
            let mut s = write(Sheet::new(), window, cx);
            let (name, closes) = (s.title.name.take(), s.overlay_closable);
            let panel = sheet::draw(s, id, shown, window, cx);
            (panel, name, closes, true)
        }
    };
    let room = window.viewport_size();
    let host = if closing {
        div()
            .id(TextSelection::scope_id(("exiting-layer", id)))
            .child(div().absolute().inset_0().child(backdrop))
            .child(panel)
            .child(div().absolute().inset_0().occlude())
    } else {
        Modal {
            focus,
            alert,
            topmost,
            dismiss_on_backdrop: backdrop_closes,
        }
        .host(TextSelection::scope_id(("modal", id)), backdrop, move |window, cx| {
            dismiss(id, window, cx)
        })
        .when_some(name, |m, n| m.aria_label(n))
        .child(panel)
    };
    let host = host
        .w(room.width)
        .h(room.height)
        .flex()
        .items_center()
        .justify_center()
        .when(sheet, |d| d.items_start());
    deferred(anchored().position(point(px(0.), px(0.))).child(host))
        .with_priority(MODAL_PRIORITY + index)
        .into_any_element()
}

/// The window owns the stack's position, even while a sheet is moving.
pub(crate) fn notification_layer(stack: Stateful<Div>) -> Div {
    div()
        .absolute()
        .inset_0()
        .child(deferred(stack).with_priority(NOTIFICATION_PRIORITY))
}
