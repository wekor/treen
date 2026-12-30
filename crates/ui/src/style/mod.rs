//! Shared visual treatments for controls and surfaces.

use std::sync::{Arc, LazyLock};

use gpui::{FontFeatures, StyleRefinement};

mod elevation;
mod focus;
pub(crate) mod graphic;
mod size;

pub use elevation::{soft_shadow, surface_shadow};
pub use focus::{focus_ring, focus_visible, halo};
pub use size::{Sizable, Size};

pub(crate) use elevation::{control_shadow, drop_shadow_color, ringed_shadow, soft_layer, surface_ring, theme_shadow};
pub(crate) use focus::{focus_ring_with_color, halo_with_color};
pub(crate) use size::{BADGE_HEIGHT, BORDER_WIDTH, COMPACT_MENU_HEIGHT, LABEL_MARK_SIZE, LabelMetrics, badge_height};

/// Keep changing digits aligned and respect explicit font settings inherited from the host.
pub(crate) fn tabular_numbers(inherited: FontFeatures) -> FontFeatures {
    static TABULAR: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
    if inherited.tag_value_list().is_empty() {
        TABULAR.clone()
    } else {
        inherited
    }
}

/// Keep overrides off the component until a caller styles a section.
pub(crate) type SectionStyle = Option<Box<StyleRefinement>>;

pub(crate) fn refine_section(style: &mut SectionStyle, apply: impl FnOnce(StyleRefinement) -> StyleRefinement) {
    let current = style.get_or_insert_with(Box::default);
    **current = apply(std::mem::take(current.as_mut()));
}
