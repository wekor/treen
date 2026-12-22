use super::{PanelGroup, PanelSize, Splitter};
use gpui::{AnimationPhase, Axis, Styled as _, px};

#[test]
fn collapsed_split_clamps_the_phase_even_when_the_rail_is_below_the_minimum() {
    for (phase, width) in [(-0.2, 48.), (0.5, 164.), (1.2, 280.)] {
        let split = Splitter::new(Axis::Horizontal, px(280.), px(200.)..=px(360.), px(80.));
        let (_, mut first, _) = split.collapsed(px(48.), AnimationPhase(phase)).panes();
        assert_eq!(first.style().size.width, Some(px(width).into()));
    }
}

#[test]
fn dividers_need_a_visible_flexible_pane_on_each_side() {
    let group = PanelGroup::new(
        Axis::Horizontal,
        [
            PanelSize::new(1., px(20.)..=px(100.), false),
            PanelSize::new(1., px(20.)..=px(100.), true),
            PanelSize::new(1., px(40.)..=px(10.), true),
            PanelSize::new(1., px(20.)..=px(100.), true),
            PanelSize::new(1., px(20.)..=px(20.), true),
        ],
    );
    assert!(!group.adjustable(1));
    assert!(group.adjustable(2));
    assert!(group.adjustable(3));
    assert!(!group.adjustable(4));
}
