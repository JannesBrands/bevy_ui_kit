//! Property tests for pure `CupertinoRefreshControlState` indicator geometry.

use super::helpers::any_f32;
use bevy_ui_cupertino::CupertinoRefreshControlState;
use proptest::prelude::*;

proptest! {
    #[test]
    fn indicator_height_is_finite_and_clamped(
        pulled_extent in any_f32(),
        indicator_extent in any_f32(),
    ) {
        let state = CupertinoRefreshControlState {
            pulled_extent,
            indicator_extent,
            ..CupertinoRefreshControlState::new()
        };
        let height = state.indicator_height();
        prop_assert!(
            height.is_finite(),
            "height={height} for pulled={pulled_extent}, extent={indicator_extent}"
        );
        if !pulled_extent.is_finite() || !indicator_extent.is_finite() {
            prop_assert_eq!(height.to_bits(), 0.0_f32.to_bits());
        } else {
            let upper = indicator_extent.max(0.0);
            let expected = pulled_extent.clamp(0.0, upper);
            prop_assert!(
                height >= 0.0 && height <= upper,
                "height={height} outside 0..={upper} for pulled={pulled_extent}, extent={indicator_extent}"
            );
            prop_assert_eq!(height.to_bits(), expected.to_bits(), "height={} != expected={} for pulled={}, extent={}", height, expected, pulled_extent, indicator_extent);
        }
    }
}
