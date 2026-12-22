//! Theme curves that complement GPUI's built-in easing functions.

// Invert x(u) = a*u³ + b*u² + c*u for the two preset Béziers below.
// Both have a strictly positive derivative throughout the unit interval.
fn parameter(time: f32, [a, b, c]: [f32; 3], iterations: usize) -> f32 {
    let mut u = time;
    for _ in 0..iterations {
        let x = ((a * u + b) * u + c) * u;
        let dx = (3. * a * u + 2. * b) * u + c;
        u -= (x - time) / dx;
    }
    u
}

// CSS cubic-bezier(0.2, 0, 0, 1).
pub(super) fn movement(time: f32) -> f32 {
    let u = parameter(time, [1.6, -1.2, 0.6], 6);
    u * u * (3. - 2. * u)
}

// CSS ease, cubic-bezier(0.25, 0.1, 0.25, 1).
pub(super) fn standard(time: f32) -> f32 {
    let u = parameter(time, [1., -0.75, 0.75], 5);
    ((-1.7 * u + 2.4) * u + 0.3) * u
}

pub(super) fn cubic_out(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

pub(super) fn back_out(t: f32) -> f32 {
    let (c1, c3) = (1.70158, 2.70158);
    1. + c3 * (t - 1.).powi(3) + c1 * (t - 1.).powi(2)
}
