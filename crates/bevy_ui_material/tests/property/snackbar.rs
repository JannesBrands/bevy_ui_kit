//! Property tests for public snackbar curve helpers.

use super::helpers::any_f32;
use bevy_ui_material::components::communication::fast_out_slow_in;
use proptest::prelude::*;

proptest! {
    #[test]
    fn fast_out_slow_in_is_finite_and_bounded(t in any_f32()) {
        let result = fast_out_slow_in(t);
        prop_assert!(result.is_finite(), "t={t} result={result}");
        prop_assert!(
            (-1.0e-5..=1.0 + 1.0e-5).contains(&result),
            "t={t} result={result}"
        );
    }

    #[test]
    fn fast_out_slow_in_maps_outside_and_non_finite_inputs(t in any_f32()) {
        let result = fast_out_slow_in(t);
        if t.is_nan() || t.to_bits() == f32::NEG_INFINITY.to_bits() {
            prop_assert_eq!(result.to_bits(), 0.0_f32.to_bits(), "t={}", t);
        } else if t.to_bits() == f32::INFINITY.to_bits() {
            prop_assert_eq!(result.to_bits(), 1.0_f32.to_bits(), "t={}", t);
        } else if t <= 0.0 {
            prop_assert_eq!(result.to_bits(), 0.0_f32.to_bits(), "t={}", t);
        } else if t >= 1.0 {
            prop_assert_eq!(result.to_bits(), 1.0_f32.to_bits(), "t={}", t);
        } else {
            prop_assert!(
                result.is_finite() && (-1.0e-5..=1.0 + 1.0e-5).contains(&result),
                "t={t} result={result}"
            );
        }
    }
}
