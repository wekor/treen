mod appearance;
mod interaction;
mod layout;
mod sections;

use super::Card;
use crate::{
    ActiveTheme as _, Button, LayoutDirection, Sizable as _,
    tests::{accessibility_nodes, press, themed_app},
};
use gpui::{
    ClickEvent, Context, InteractiveElement, IntoElement, Modifiers, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, point, px,
};

fn fill_at(window: &Window, at: gpui::Point<gpui::Pixels>) -> Option<gpui::Hsla> {
    let point = at.scale(window.scale_factor());
    window
        .painted_quads()
        .into_iter()
        .rfind(|q| {
            !q.background.is_transparent() && q.bounds.contains(&point) && q.content_mask.bounds.contains(&point)
        })
        .and_then(|q| q.background.as_solid())
}
