use gpui::TestAppContext;

use super::{MenuArrow, MenuEffect, MenuPanel, MenuRow, MenuState};
use crate::{LayoutDirection, PopupAction};

#[derive(Clone, Copy)]
enum Row {
    Skip,
    Command,
    Sub,
}

struct Panel(&'static [Row]);

impl MenuPanel for Panel {
    fn row_count(&self) -> usize {
        self.0.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow<'_>> {
        let submenu = match self.0.get(index)? {
            Row::Skip => return None,
            Row::Command => false,
            Row::Sub => true,
        };
        Some(MenuRow { label: None, submenu })
    }
}

#[test]
fn dismissal_restores_the_trigger_once_and_respects_a_new_focus_target() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let trigger = cx.focus_handle();
        let other = cx.focus_handle();
        for moved in [false, true] {
            let mut menu = MenuState::new(Panel(&[Row::Command]), cx.focus_handle());
            trigger.focus(window, cx);
            menu.focus_from(Some(&trigger), window, cx);
            assert!(menu.focus().is_focused(window));
            if moved {
                other.focus(window, cx);
            }
            assert!(menu.dismiss(window, cx));
            let expected = if moved { &other } else { &trigger };
            assert!(expected.is_focused(window));
            assert!(menu.target().is_none());
            other.focus(window, cx);
            assert!(!menu.dismiss(window, cx));
            assert!(other.is_focused(window));
            assert_eq!(menu.activate(0, 0, true), MenuEffect::None);
        }
    });
}

#[test]
fn hover_then_keyboard_entry_reuses_the_panel_and_skips_disabled_rows() {
    let app = TestAppContext::single();
    let mut menu = app.update(|cx| MenuState::new(Panel(&[Row::Sub]), cx.focus_handle()));
    menu.open_submenu(0, 0, false, |_| Panel(&[Row::Skip, Row::Command]));
    assert_eq!(menu.active_depth(), 0);
    assert_eq!(menu.levels()[1].selected, None);
    assert_eq!(
        menu.command(PopupAction::Confirm),
        MenuEffect::Open {
            depth: 0,
            index: 0,
            enter: true
        }
    );
    menu.open_submenu(0, 0, true, |_| panic!("rebuilt visible child"));
    assert_eq!(menu.active_depth(), 1);
    assert_eq!(
        menu.command(PopupAction::Confirm),
        MenuEffect::Invoke { depth: 1, index: 1 }
    );
    assert_eq!(menu.command(PopupAction::Dismiss), MenuEffect::Redraw);
    assert_eq!(menu.active_depth(), 0);
    assert_eq!(menu.levels()[0].selected, Some(0));
    assert_eq!(menu.command(PopupAction::Dismiss), MenuEffect::Dismiss);
}

#[test]
fn attaching_a_menu_discards_its_previous_selection_and_open_branch() {
    let app = TestAppContext::single();
    let mut menu = app.update(|cx| MenuState::new(Panel(&[Row::Sub]), cx.focus_handle()));
    menu.open_submenu_from(0, 0, false, |_, focus| {
        let mut child = MenuState::new(Panel(&[Row::Sub]), focus);
        child.open_submenu(0, 0, true, |_| Panel(&[Row::Command]));
        child
    });
    assert_eq!(menu.active_depth(), 0);
    assert_eq!(menu.levels().len(), 2);
    assert_eq!(menu.levels()[1].selected, None);
    assert_eq!(menu.levels()[1].open, None);

    menu.open_submenu_from(0, 0, true, |_, _| panic!("rebuilt visible child"));
    assert_eq!(menu.active_depth(), 1);
    assert_eq!(menu.levels()[1].selected, Some(0));
}

#[test]
fn empty_and_disabled_submenus_cannot_leave_a_stale_branch() {
    let app = TestAppContext::single();
    let mut menu = app.update(|cx| MenuState::new(Panel(&[Row::Skip, Row::Sub, Row::Sub]), cx.focus_handle()));
    menu.open_submenu(0, 0, true, |_| panic!("built disabled child"));
    menu.open_submenu(0, 1, false, |_| Panel(&[Row::Sub]));
    menu.open_submenu(1, 0, true, |_| Panel(&[Row::Command]));
    assert_eq!(menu.active_depth(), 2);
    menu.open_submenu(0, 2, true, |_| Panel(&[]));
    assert_eq!(menu.active_depth(), 0);
    assert_eq!(menu.levels().len(), 1);
    assert_eq!(menu.levels()[0].open, None);
    assert!(menu.panel_mut(1).is_none());
    assert_eq!(menu.activate(1, 0, true), MenuEffect::None);
    assert_eq!(menu.activate(0, 0, true), MenuEffect::None);
}

#[test]
fn escaping_a_hovered_panel_restores_its_trigger_before_closing_the_root() {
    let app = TestAppContext::single();
    let mut menu = app.update(|cx| MenuState::new(Panel(&[Row::Command, Row::Sub]), cx.focus_handle()));
    menu.open_submenu(0, 1, false, |_| Panel(&[Row::Command]));
    assert_eq!(menu.command(PopupAction::Dismiss), MenuEffect::Redraw);
    assert_eq!(menu.levels().len(), 1);
    assert_eq!(menu.levels()[0].selected, Some(1));
    assert_eq!(menu.arrow(MenuArrow::Right, LayoutDirection::Rtl), MenuEffect::None);
    assert_eq!(
        menu.arrow(MenuArrow::Left, LayoutDirection::Rtl),
        MenuEffect::Open {
            depth: 0,
            index: 1,
            enter: true
        }
    );
}

#[test]
fn submenu_travel_uses_the_actual_side_and_stops_on_reversal_or_vertical_motion() {
    use super::pointer::moving_toward_submenu;
    use gpui::{Bounds, point, px, size};

    let exit = point(px(200.), px(60.));
    for (left, sign) in [(300., 1.), (0., -1.)] {
        let panel = Bounds::new(point(px(left), px(10.)), size(px(100.), px(150.)));
        let near = point(exit.x + px(30. * sign), px(70.));
        let far = point(exit.x + px(70. * sign), px(110.));
        assert!(moving_toward_submenu(panel, exit, exit, near));
        assert!(moving_toward_submenu(panel, exit, near, far));
        assert!(!moving_toward_submenu(panel, exit, far, near));
        assert!(!moving_toward_submenu(panel, exit, near, point(near.x, px(80.))));
        assert!(!moving_toward_submenu(panel, exit, near, point(far.x, px(155.))));
    }
}
