//! Property tests for pure slider state normalization, snapping, and
//! accessibility text helpers.

use bevy_ui_material::components::selection::Md3SliderState;
use proptest::prelude::*;

fn any_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::MIN),
        Just(f32::MAX),
        Just(f32::MIN_POSITIVE),
        Just(-f32::MIN_POSITIVE),
        Just(f32::from_bits(1)),
        Just(-f32::from_bits(1)),
        Just(f32::from_bits(0x007f_ffff)),
        -1.0e12_f32..1.0e12_f32,
        -1.0_f32..1.0_f32,
    ]
}

fn any_steps() -> impl Strategy<Value = Option<u32>> {
    prop_oneof![
        Just(None),
        Just(Some(0)),
        Just(Some(1)),
        Just(Some(u32::MAX)),
        any::<u32>().prop_map(Some),
    ]
}

fn any_state() -> impl Strategy<Value = Md3SliderState> {
    (any_f32(), any_f32(), any_f32(), any_f32(), any_steps()).prop_map(
        |(min, max, value, range_end, steps)| {
            let mut state = Md3SliderState::new();
            state.min = min;
            state.max = max;
            state.value = value;
            state.range_end = range_end;
            state.steps = steps;
            state
        },
    )
}

fn is_unit_percentage(text: &str) -> bool {
    text.strip_suffix('%')
        .and_then(|digits| digits.parse::<i32>().ok())
        .is_some_and(|percent| (0..=100).contains(&percent))
}

proptest! {
    #[test]
    fn normalized_values_are_finite_and_in_unit_interval(state in any_state()) {
        let min = state.min;
        let max = state.max;
        let normalized = state.normalized_value();
        let range_end = state.normalized_range_end();
        prop_assert!(
            normalized.is_finite() && (0.0..=1.0).contains(&normalized),
            "min={min} max={max} normalized={normalized}"
        );
        prop_assert!(
            range_end.is_finite() && (0.0..=1.0).contains(&range_end),
            "min={min} max={max} range_end={range_end}"
        );
    }

    #[test]
    fn snapped_value_is_finite_and_within_finite_bounds(state in any_state()) {
        let min = state.min;
        let max = state.max;
        let value = state.value;
        let snapped = state.snapped_value();
        prop_assert!(
            snapped.is_finite(),
            "min={min} max={max} value={value} snapped={snapped}"
        );
        if min.is_finite() && max.is_finite() {
            let (low, high) = if min <= max { (min, max) } else { (max, min) };
            prop_assert!(
                snapped >= low && snapped <= high,
                "min={min} max={max} value={value} snapped={snapped} \
                 bounds=[{low}, {high}]"
            );
        }
    }

    #[test]
    fn semantic_value_text_is_a_unit_percentage(state in any_state()) {
        let min = state.min;
        let max = state.max;
        let value = state.value;
        let text = state.semantic_value_text(value);
        prop_assert!(
            is_unit_percentage(&text),
            "min={min} max={max} value={value} text={text:?}"
        );
    }

    #[test]
    fn semantic_neighbor_texts_are_deterministic_unit_percentages(state in any_state()) {
        let min = state.min;
        let max = state.max;
        let value = state.value;
        let (increased, decreased) = state.semantic_neighbor_texts(value);
        prop_assert!(
            is_unit_percentage(&increased),
            "min={min} max={max} value={value} increased={increased:?}"
        );
        prop_assert!(
            is_unit_percentage(&decreased),
            "min={min} max={max} value={value} decreased={decreased:?}"
        );
        let (increased_again, decreased_again) = state.semantic_neighbor_texts(value);
        prop_assert_eq!(increased, increased_again);
        prop_assert_eq!(decreased, decreased_again);
    }

    #[test]
    fn set_bounds_repairs_bounds_and_keeps_values_in_range(
        min in any_f32(),
        max in any_f32(),
        value in any_f32(),
        range_end in any_f32(),
        steps in any_steps(),
    ) {
        let mut state = Md3SliderState::new();
        state.value = value;
        state.range_end = range_end;
        state.steps = steps;
        state.set_bounds(min, max);
        if min.is_finite() && max.is_finite() {
            let bounds_min = state.min;
            let bounds_max = state.max;
            let bounded_value = state.value;
            let bounded_end = state.range_end;
            prop_assert!(bounds_min.is_finite() && bounds_max.is_finite());
            prop_assert!(bounds_min <= bounds_max);
            prop_assert!(bounded_value.is_finite());
            prop_assert!(bounded_end.is_finite());
            prop_assert!(
                bounded_value >= bounds_min && bounded_value <= bounds_max,
                "value={bounded_value} bounds=[{bounds_min}, {bounds_max}]"
            );
            prop_assert!(
                bounded_end >= bounds_min && bounded_end <= bounds_max,
                "range_end={bounded_end} bounds=[{bounds_min}, {bounds_max}]"
            );
        } else {
            prop_assert_eq!(state.min.to_bits(), 0.0_f32.to_bits());
            prop_assert_eq!(state.max.to_bits(), 1.0_f32.to_bits());
        }
        let normalized = state.normalized_value();
        prop_assert!(normalized.is_finite() && (0.0..=1.0).contains(&normalized));
    }
}
