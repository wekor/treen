use super::SliderScale;
use gpui::Axis;

#[test]
fn fractional_stops_round_from_the_minimum_and_both_ends_are_reachable() {
    for (start, end, step, count) in [
        (0., 0.07, 0.01, 7),
        (1., 1.1, 0.1, 1),
        (2., 2.2, 0.01, 20),
        (-1.87, -1.67, 0.2, 1),
        (-0.5, 0.5, 0.1, 10),
        (3., 15., 5., 3),
        (0., 0.35, 0.1, 4),
        (0., 0.3, 1., 1),
    ] {
        let mut s = SliderScale::new(start..=end, step, start);
        let mut forward = vec![s.value()];
        for _ in 0..count {
            let next = s.advance(1);
            assert!(next > s.value(), "{s:?}");
            s = SliderScale::new(start..=end, step, next);
            forward.push(s.value());
        }
        assert_eq!(s.value(), end);
        assert_eq!(s.advance(1), end);
        for expected in forward.into_iter().rev().skip(1) {
            s = SliderScale::new(start..=end, step, s.advance(-1));
            assert_eq!(s.value(), expected);
        }
        assert_eq!(s.advance(-1), start);
    }
    assert_eq!(SliderScale::new(3.0..=15., 5., 14.5).value(), 15.);
    assert_eq!(SliderScale::new(3.0..=15., 5., 11.).value(), 13.);
}

#[test]
fn invalid_inputs_always_produce_finite_values_and_fractions() {
    for (a, b) in [
        (1., 1.),
        (5., 2.),
        (f64::NAN, 2.),
        (1., f64::INFINITY),
        (-f64::MAX, f64::MAX),
        (0., 10.),
    ] {
        for input in [f64::NEG_INFINITY, f64::NAN, f64::INFINITY, 0., -1., 1e-320] {
            let s = SliderScale::new(a..=b, input, input);
            assert!(s.value().is_finite());
            assert!((0.0..=1.).contains(&s.fraction()));
            assert_eq!(s.adjustable(), a == 0.);
            assert!(s.advance(1).is_finite());
        }
    }
}

#[test]
fn reversal_only_affects_arrows_along_the_slider_axis() {
    let scale = SliderScale::new(0.0..=100., 1., 50.);
    for (axis, along, across) in [
        (Axis::Horizontal, ["left", "right"], ["down", "up"]),
        (Axis::Vertical, ["down", "up"], ["left", "right"]),
    ] {
        for (key, expected) in along.into_iter().zip([49., 51.]) {
            assert_eq!(scale.key(key, axis, false), Some(expected));
            assert_eq!(scale.key(key, axis, true), Some(100. - expected));
        }
        for (key, expected) in across.into_iter().zip([49., 51.]) {
            assert_eq!(scale.key(key, axis, true), Some(expected));
        }
        for (key, expected) in [("home", 0.), ("end", 100.), ("pagedown", 40.), ("pageup", 60.)] {
            assert_eq!(scale.key(key, axis, true), Some(expected));
        }
    }
}
