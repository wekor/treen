//! Two-pane and multi-pane resizing.

mod panels;
mod splitter;
#[cfg(test)]
mod tests;

pub use panels::{OnPanelResize, PanelGroup, PanelSize};
pub use splitter::{OnResize, Splitter, resize_handle};
