//! Shared visual treatments for controls and surfaces.

use gpui::StyleRefinement;

mod elevation;
mod focus;
pub(crate) mod graphic;
mod size;

pub use elevation::{soft_shadow, surface_shadow};
pub use focus::{focus_ring, focus_visible, halo};
pub use size::{Sizable, Size};

pub(crate) use elevation::{control_shadow, drop_shadow_color, large_shadow, menu_shadow, soft_layer};
pub(crate) use focus::{focus_ring_with_color, halo_with_color};
pub(crate) use size::{
    BADGE_HEIGHT, BORDER_WIDTH, COMPACT_MENU_HEIGHT, LABEL_MARK_SIZE, LabelMetrics, badge_height, inline_gap,
};

/// Keep overrides off the component until a caller styles a section.
pub(crate) type SectionStyle = Option<Box<StyleRefinement>>;

pub(crate) fn refine_section(style: &mut SectionStyle, apply: impl FnOnce(StyleRefinement) -> StyleRefinement) {
    let current = style.get_or_insert_with(Box::default);
    **current = apply(std::mem::take(current.as_mut()));
}
