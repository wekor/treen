//! Interruptible transitions and frame requests for GPUI views.

mod frame;
#[cfg(test)]
mod tests;
mod transition;

pub use frame::request_frame;
pub use transition::Transition;
