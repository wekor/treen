//! Controlled boolean and single-choice inputs.

mod radio;
#[cfg(test)]
mod tests;
mod toggle;

pub use radio::{RadioOption, radio_group};
pub use toggle::{OnToggle, checkbox, switch};
