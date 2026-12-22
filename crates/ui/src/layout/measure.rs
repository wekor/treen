//! Observe component bounds without affecting the surrounding layout.

use std::cell::Cell;
use std::rc::Rc;

use gpui::*;

/// Store the rounded width of a positioned container and notify the view after layout if it changed.
///
/// The container can size itself to its other children. For a viewport with a known
/// size, [`container_query`] can build the contents with that size in the same frame.
#[must_use = "add the measurement element to the container whose width you want to observe"]
pub fn measure<V: 'static>(room: &Rc<Cell<Pixels>>, cx: &Context<V>) -> impl IntoElement + use<V> {
    let (room, view) = (room.clone(), cx.weak_entity());
    let prepaint = move |bounds: Bounds<Pixels>, _: &mut Window, cx: &mut App| {
        let width = bounds.size.width.round();
        if width == room.get() {
            return;
        }
        room.set(width);
        // Defer until the window can schedule another draw for the view being measured.
        cx.defer(move |cx| {
            if view.is_upgradable() {
                cx.notify(view.entity_id());
            }
        });
    };
    canvas(prepaint, |_, _, _, _| {}).absolute().size_full()
}

/// Read the host's padding box without adding an item to the flex layout.
pub(crate) fn measure_bounds(f: impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static) -> impl IntoElement {
    canvas(f, |_, _, _, _| {}).absolute().inset_0()
}

#[cfg(test)]
mod tests {
    use super::measure;
    use gpui::{
        AppContext as _, Context, IntoElement, ParentElement as _, Pixels, Render, Styled as _, TestAppContext, Window,
        div, px, size,
    };
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn measuring_preserves_intrinsic_height_and_only_notifies_on_rounded_width_changes() {
        struct Host {
            width: Pixels,
            room: Rc<Cell<Pixels>>,
        }

        impl Render for Host {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .child(
                        div()
                            .relative()
                            .w(self.width)
                            .child(div().h(px(90.)))
                            .child(measure(&self.room, cx)),
                    )
                    .on_children_prepainted(|children, _, _| assert_eq!(children[0].size.height, px(90.)))
            }
        }

        let mut app = TestAppContext::single();
        let room = Rc::<Cell<Pixels>>::default();
        let (host, cx) = app.add_window_view(|_, _| Host {
            width: px(200.),
            room: room.clone(),
        });
        cx.simulate_scale_factor_change(2.);
        let notices = Rc::<Cell<usize>>::default();
        let count = notices.clone();
        let _subscription = cx.update(|_, cx| cx.observe(&host, move |_, _| count.set(count.get() + 1)));
        for (width, expected, total) in [(220., 220., 1), (220.5, 221., 2), (221., 221., 2), (221., 221., 2)] {
            cx.update(|w, cx| {
                host.update(cx, |host, _| host.width = px(width));
                w.refresh();
                w.draw(cx).clear(cx);
            });
            assert_eq!(room.get(), px(expected));
            assert_eq!(notices.get(), total);
        }
    }

    #[test]
    fn a_pending_width_change_does_not_retain_the_owner() {
        let mut app = TestAppContext::single();
        let cx = app.add_empty_window();
        let room = Rc::<Cell<Pixels>>::default();
        cx.draw(Default::default(), size(px(240.), px(90.)), |_, cx| {
            let owner = cx.new(|_| ());
            let observer = owner.update(cx, |_, cx| measure(&room, cx));
            let weak = owner.downgrade();
            cx.defer(move |_| {
                drop(owner);
                assert!(!weak.is_upgradable());
            });
            div().relative().size_full().child(observer)
        });
        assert_eq!(room.get(), px(240.));
    }
}
