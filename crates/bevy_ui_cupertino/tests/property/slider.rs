//! Property tests for pure `CupertinoSliderState` value normalization.

use bevy_ui_cupertino::CupertinoSliderState;
use proptest::prelude::*;

fn any_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(f32::from_bits(0xffc0_0001)),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::MIN_POSITIVE),
        Just(-f32::MIN_POSITIVE),
        Just(f32::from_bits(1)),
        Just(-f32::from_bits(1)),
        Just(f32::MIN),
        Just(f32::MAX),
        -1.0e12_f32..1.0e12_f32,
        -1.0_f32..1.0_f32,
    ]
}

fn finite_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::MIN_POSITIVE),
        Just(-f32::MIN_POSITIVE),
        Just(f32::from_bits(1)),
        Just(-f32::from_bits(1)),
        Just(f32::MIN),
        Just(f32::MAX),
        -1.0e12_f32..1.0e12_f32,
        -1.0_f32..1.0_f32,
    ]
}

fn any_divisions() -> impl Strategy<Value = Option<u32>> {
    prop_oneof![
        Just(None),
        Just(Some(0)),
        Just(Some(1)),
        Just(Some(2)),
        Just(Some(u32::MAX)),
        any::<u32>().prop_map(Some),
    ]
}

const fn same_value(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits()
        || (a.abs().to_bits() == 0.0_f32.to_bits() && b.abs().to_bits() == 0.0_f32.to_bits())
}

fn slider(value: f32, min: f32, max: f32, divisions: Option<u32>) -> CupertinoSliderState {
    let mut state = CupertinoSliderState::new(0.0);
    state.value = value;
    state.drag_position = value;
    state.min = min;
    state.max = max;
    state.divisions = divisions;
    state
}

proptest! {
    #[test]
    fn normalized_value_is_finite_and_bounded(
        value in any_f32(),
        bound_a in any_f32(),
        bound_b in any_f32(),
    ) {
        let state = slider(value, bound_a, bound_b, None);
        let normalized = state.normalized_value();
        prop_assert!(
            normalized.is_finite(),
            "normalized={normalized} for value={value}, min={bound_a}, max={bound_b}"
        );
        prop_assert!((0.0..=1.0).contains(&normalized));
    }

    #[test]
    fn normalized_value_is_monotone_in_finite_value(
        value_a in finite_f32(),
        value_b in finite_f32(),
        bound_a in finite_f32(),
        bound_b in finite_f32(),
    ) {
        let (min, max) = if bound_a <= bound_b {
            (bound_a, bound_b)
        } else {
            (bound_b, bound_a)
        };
        prop_assume!(max > min);
        let (low, high) = if value_a <= value_b {
            (value_a, value_b)
        } else {
            (value_b, value_a)
        };
        let low_normalized = slider(low, min, max, None).normalized_value();
        let high_normalized = slider(high, min, max, None).normalized_value();
        prop_assert!(
            low_normalized <= high_normalized,
            "normalized({low})={low_normalized} > normalized({high})={high_normalized} on {min}..={max}"
        );
    }

    #[test]
    fn quantize_is_finite_and_respects_finite_bounds(
        value in any_f32(),
        bound_a in finite_f32(),
        bound_b in finite_f32(),
        divisions in any_divisions(),
    ) {
        let state = slider(0.0, bound_a, bound_b, divisions);
        let (lo, hi) = if bound_a <= bound_b {
            (bound_a, bound_b)
        } else {
            (bound_b, bound_a)
        };
        let quantized = state.quantize(value);
        prop_assert!(
            quantized.is_finite(),
            "quantized={quantized} for value={value}, bounds=({bound_a}, {bound_b}), divisions={divisions:?}"
        );
        prop_assert!(
            quantized >= lo && quantized <= hi,
            "quantized={quantized} outside {lo}..={hi}"
        );
    }

    #[test]
    fn quantize_handles_non_finite_bounds(
        value in any_f32(),
        bound_a in any_f32(),
        bound_b in any_f32(),
        divisions in any_divisions(),
    ) {
        prop_assume!(!bound_a.is_finite() || !bound_b.is_finite());
        let state = slider(0.0, bound_a, bound_b, divisions);
        let quantized = state.quantize(value);
        prop_assert!(
            quantized.is_finite(),
            "quantized={quantized} for value={value}, bounds=({bound_a}, {bound_b})"
        );
    }

    #[test]
    fn continuous_quantize_clamps_to_ordered_bounds(
        value in finite_f32(),
        bound_a in finite_f32(),
        bound_b in finite_f32(),
    ) {
        let (lo, hi) = if bound_a <= bound_b {
            (bound_a, bound_b)
        } else {
            (bound_b, bound_a)
        };
        let state = slider(0.0, lo, hi, None);
        let quantized = state.quantize(value);
        let expected = value.clamp(lo, hi);
        prop_assert!(
            same_value(quantized, expected),
            "quantized={quantized}, expected={expected} for value={value} on {lo}..={hi}"
        );
    }

    #[test]
    fn set_value_is_finite_and_respects_finite_bounds(
        value in any_f32(),
        bound_a in finite_f32(),
        bound_b in finite_f32(),
        divisions in any_divisions(),
    ) {
        let (lo, hi) = if bound_a <= bound_b {
            (bound_a, bound_b)
        } else {
            (bound_b, bound_a)
        };
        let mut state = slider(0.0, bound_a, bound_b, divisions);
        let returned = state.set_value(value);
        prop_assert!(
            returned.is_finite(),
            "returned={returned} for value={value}, bounds=({bound_a}, {bound_b})"
        );
        prop_assert_eq!(returned.to_bits(), state.value.to_bits());
        prop_assert!(state.drag_position.is_finite());
        prop_assert!(state.value.is_finite());
        prop_assert!(
            state.drag_position >= lo && state.drag_position <= hi,
            "drag_position={} outside {lo}..={hi}",
            state.drag_position
        );
        prop_assert!(
            state.value >= lo && state.value <= hi,
            "value={} outside {lo}..={hi}",
            state.value
        );
        let normalized = state.normalized_value();
        prop_assert!(normalized.is_finite());
        prop_assert!((0.0..=1.0).contains(&normalized));
    }

    #[test]
    fn set_value_with_non_finite_bounds_is_finite(
        value in any_f32(),
        bound_a in any_f32(),
        bound_b in any_f32(),
        divisions in any_divisions(),
    ) {
        prop_assume!(!bound_a.is_finite() || !bound_b.is_finite());
        let mut state = slider(0.0, bound_a, bound_b, divisions);
        let returned = state.set_value(value);
        prop_assert!(
            returned.is_finite(),
            "returned={returned} for value={value}, bounds=({bound_a}, {bound_b})"
        );
        prop_assert!(state.value.is_finite());
        prop_assert!(state.drag_position.is_finite());
        prop_assert_eq!(returned.to_bits(), state.value.to_bits());
        let normalized = state.normalized_value();
        prop_assert!(normalized.is_finite());
        prop_assert!((0.0..=1.0).contains(&normalized));
    }
}
