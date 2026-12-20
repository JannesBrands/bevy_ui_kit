//! Property tests for pure motion and numeric curve logic.
//!
//! Covers `EasingCurve::ease`, the cubic-bezier solvers, and the documented
//! spring/move/interpolation helper invariants. Generated inputs include NaN,
//! infinities, signed zeros, subnormals, and extreme finite values; assertions
//! stay on documented invariants rather than implementation details.

use bevy_ui_foundation::motion::{DEFAULT_ELASTIC_PERIOD, EasingCurve};
use bevy_ui_foundation::numeric::{
    cubic_bezier_ease, cubic_bezier_ease_const, lerp, move_towards, spring_solution,
};
use proptest::prelude::*;

fn any_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(f32::INFINITY),
        Just(f32::NEG_INFINITY),
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::MIN_POSITIVE),
        Just(-f32::MIN_POSITIVE),
        Just(f32::from_bits(1)),
        Just(-f32::from_bits(1)),
        Just(f32::from_bits(0x007f_ffff)),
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
        -1.0e12_f32..=1.0e12_f32,
        -1.0_f32..=1.0_f32,
    ]
}

fn non_finite_f32() -> impl Strategy<Value = f32> {
    prop_oneof![Just(f32::NAN), Just(f32::INFINITY), Just(f32::NEG_INFINITY),]
}

fn unit_interval_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(1.0_f32),
        Just(f32::from_bits(1)),
        Just(f32::from_bits(1.0_f32.to_bits() - 1)),
        0.0_f32..=1.0_f32,
    ]
}

fn endpoint_time_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(-f32::from_bits(1)),
        Just(1.0_f32),
        Just(f32::from_bits(1.0_f32.to_bits() + 1)),
        Just(-1.0_f32),
        Just(2.0_f32),
        Just(f32::MIN),
        Just(f32::MAX),
        -1.0e12_f32..=0.0_f32,
        1.0_f32..=1.0e12_f32,
    ]
}

fn moderate_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::from_bits(1)),
        Just(-f32::from_bits(1)),
        -100.0_f32..=100.0_f32,
    ]
}

const fn is_exact_zero(value: f32) -> bool {
    value.to_bits().trailing_zeros() >= 31
}

const fn is_exact_one(value: f32) -> bool {
    value.to_bits() == 1.0_f32.to_bits()
}

const fn same_f32_or_both_nan(actual: f32, expected: f32) -> bool {
    if expected.is_nan() {
        actual.is_nan()
    } else {
        actual.to_bits() == expected.to_bits()
    }
}

fn builtin_unit_curves() -> impl Strategy<Value = EasingCurve> {
    prop::sample::select(vec![
        EasingCurve::Linear,
        EasingCurve::EaseIn,
        EasingCurve::EaseOut,
        EasingCurve::EaseInOut,
        EasingCurve::Emphasized,
        EasingCurve::Ease,
        EasingCurve::FastOutSlowIn,
        EasingCurve::SlowMiddle,
        EasingCurve::EaseOutBack,
        EasingCurve::EaseInBack,
        EasingCurve::EaseInOutBack,
        EasingCurve::EaseInOutCubic,
        EasingCurve::EaseInOutQuart,
        EasingCurve::EaseInOutQuint,
        EasingCurve::EaseInOutExpo,
        EasingCurve::EaseInOutCirc,
        EasingCurve::EaseInOutSine,
        EasingCurve::EaseInOutQuad,
        EasingCurve::EaseOutCubic,
        EasingCurve::EaseOutQuart,
        EasingCurve::EaseOutQuint,
        EasingCurve::EaseOutExpo,
        EasingCurve::EaseOutCirc,
        EasingCurve::EaseOutSine,
        EasingCurve::EaseOutQuad,
        EasingCurve::EaseInCubic,
        EasingCurve::EaseInQuart,
        EasingCurve::EaseInQuint,
        EasingCurve::EaseInExpo,
        EasingCurve::EaseInCirc,
        EasingCurve::EaseInSine,
        EasingCurve::EaseInQuad,
        EasingCurve::LinearToEaseOut,
        EasingCurve::EaseInToLinear,
        EasingCurve::FastLinearToSlowEaseIn,
        EasingCurve::Decelerate,
        EasingCurve::EmphasizedCubic,
        EasingCurve::FastEaseInToSlowEaseOut,
        EasingCurve::BounceOut,
        EasingCurve::BounceIn,
        EasingCurve::BounceInOut,
    ])
}

fn sane_elastic_curve() -> impl Strategy<Value = EasingCurve> {
    (
        prop_oneof![Just(DEFAULT_ELASTIC_PERIOD), 0.05_f32..=2.0_f32],
        0_u8..3,
    )
        .prop_map(|(period, kind)| match kind {
            0 => EasingCurve::elastic_out(period),
            1 => EasingCurve::elastic_in(period),
            _ => EasingCurve::elastic_in_out(period),
        })
}

fn arbitrary_elastic_curve() -> impl Strategy<Value = EasingCurve> {
    (any_f32(), 0_u8..3).prop_map(|(period, kind)| match kind {
        0 => EasingCurve::ElasticOut { period },
        1 => EasingCurve::ElasticIn { period },
        _ => EasingCurve::ElasticInOut { period },
    })
}

fn cubic_points_from_tuple(points: (f32, f32, f32, f32)) -> [f32; 4] {
    points.into()
}

fn point_from_tuple(point: (f32, f32)) -> [f32; 2] {
    point.into()
}

fn any_cubic_points() -> impl Strategy<Value = [f32; 4]> {
    (any_f32(), any_f32(), any_f32(), any_f32()).prop_map(cubic_points_from_tuple)
}

fn sane_cubic_points() -> impl Strategy<Value = [f32; 4]> {
    (
        0.0_f32..=1.0_f32,
        -2.0_f32..=2.0_f32,
        0.0_f32..=1.0_f32,
        -2.0_f32..=2.0_f32,
    )
        .prop_map(cubic_points_from_tuple)
}

fn moderate_cubic_points() -> impl Strategy<Value = [f32; 4]> {
    (
        0.05_f32..=0.95_f32,
        -2.0_f32..=2.0_f32,
        0.05_f32..=0.95_f32,
        -2.0_f32..=2.0_f32,
    )
        .prop_map(cubic_points_from_tuple)
}

fn any_point() -> impl Strategy<Value = [f32; 2]> {
    (any_f32(), any_f32()).prop_map(point_from_tuple)
}

fn sane_point() -> impl Strategy<Value = [f32; 2]> {
    (-1.5_f32..=1.5_f32, -1.5_f32..=1.5_f32).prop_map(point_from_tuple)
}

fn sane_midpoint() -> impl Strategy<Value = [f32; 2]> {
    (0.1_f32..=0.9_f32, 0.1_f32..=0.9_f32).prop_map(point_from_tuple)
}

fn sane_three_point_cubic() -> impl Strategy<Value = EasingCurve> {
    (
        sane_point(),
        sane_point(),
        sane_midpoint(),
        sane_point(),
        sane_point(),
    )
        .prop_map(|(a1, b1, midpoint, a2, b2)| EasingCurve::ThreePointCubic {
            a1,
            b1,
            midpoint,
            a2,
            b2,
        })
}

fn sane_interval_curve() -> impl Strategy<Value = EasingCurve> {
    (0.0_f32..=0.75_f32, 0.01_f32..=0.25_f32, sane_cubic_points()).prop_map(
        |(begin, span, inner)| EasingCurve::Interval {
            begin,
            end: begin + span,
            inner,
        },
    )
}

fn sane_split_curve() -> impl Strategy<Value = EasingCurve> {
    (any_f32(), sane_cubic_points(), sane_cubic_points()).prop_map(
        |(split, begin_curve, end_curve)| EasingCurve::Split {
            split,
            begin_curve,
            end_curve,
        },
    )
}

fn sane_curve() -> impl Strategy<Value = EasingCurve> {
    prop_oneof![
        builtin_unit_curves(),
        sane_elastic_curve(),
        any::<u32>().prop_map(EasingCurve::saw_tooth),
        sane_cubic_points().prop_map(EasingCurve::Cubic),
        sane_interval_curve(),
        sane_cubic_points().prop_map(EasingCurve::Flipped),
        sane_split_curve(),
        sane_three_point_cubic(),
    ]
}

fn total_curve() -> impl Strategy<Value = EasingCurve> {
    prop_oneof![
        builtin_unit_curves(),
        arbitrary_elastic_curve(),
        any::<u32>().prop_map(EasingCurve::saw_tooth),
        any_cubic_points().prop_map(EasingCurve::Cubic),
        (any_f32(), any_f32(), any_cubic_points())
            .prop_map(|(begin, end, inner)| { EasingCurve::Interval { begin, end, inner } }),
        any_cubic_points().prop_map(EasingCurve::Flipped),
        (any_f32(), any_cubic_points(), any_cubic_points(),).prop_map(
            |(split, begin_curve, end_curve)| EasingCurve::Split {
                split,
                begin_curve,
                end_curve,
            }
        ),
        any_f32().prop_map(EasingCurve::Threshold),
        (
            any_point(),
            any_point(),
            any_point(),
            any_point(),
            any_point(),
        )
            .prop_map(|(a1, b1, midpoint, a2, b2)| EasingCurve::ThreePointCubic {
                a1,
                b1,
                midpoint,
                a2,
                b2,
            }),
    ]
}

fn preset_spring_params() -> impl Strategy<Value = (f32, f32, f32)> {
    let presets: Vec<(f32, f32, f32)> = vec![
        (0.5_f32, 100.0_f32, 15.556_349_f32),
        (0.3_f32, 75.0_f32, 12.332_883_f32),
        (1.0_f32, 9_805_164.0_f32, 990_220.2_f32),
        (1.0_f32, 100.0_f32, 20.0_f32),
        (1.0_f32, 100.0_f32, 6.0_f32),
        (1.0_f32, 100.0_f32, 0.0_f32),
    ];
    prop::sample::select(presets)
}

fn sane_spring_params() -> impl Strategy<Value = (f32, f32, f32)> {
    prop_oneof![
        preset_spring_params(),
        (
            0.1_f32..=10.0_f32,
            0.1_f32..=1000.0_f32,
            prop_oneof![
                Just(0.0_f32),
                0.1_f32..=0.75_f32,
                Just(1.0_f32),
                1.25_f32..=5.0_f32,
            ],
        )
            .prop_map(|(mass, stiffness, ratio)| {
                let damping = ratio * 2.0 * (mass * stiffness).sqrt();
                (mass, stiffness, damping)
            }),
    ]
}

fn invalid_positive_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        non_finite_f32(),
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(-f32::from_bits(1)),
        Just(f32::MIN),
        -1.0e6_f32..=0.0_f32,
    ]
}

fn invalid_negative_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        non_finite_f32(),
        Just(-f32::from_bits(1)),
        Just(f32::MIN),
        -1.0e6_f32..=-1.0e-6_f32,
    ]
}

fn positive_finite_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::from_bits(1)),
        Just(f32::MIN_POSITIVE),
        Just(f32::MAX),
        1.0e-6_f32..=1.0e6_f32,
    ]
}

fn reachable_move_case() -> impl Strategy<Value = (f32, f32, f32)> {
    (-1.0e6_f32..=1.0e6_f32, -1.0e6_f32..=1.0e6_f32).prop_flat_map(|(current, target)| {
        let delta = (target - current).abs();
        let minimum = delta.max(f32::from_bits(1));
        let max_delta = prop_oneof![Just(minimum), (minimum..=f32::MAX)];
        (Just(current), Just(target), max_delta)
    })
}

fn sane_lerp_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(0.0_f32),
        Just(-0.0_f32),
        Just(f32::MIN_POSITIVE),
        Just(-f32::MIN_POSITIVE),
        Just(f32::from_bits(1)),
        Just(-f32::from_bits(1)),
        -1.0e4_f32..=1.0e4_f32,
    ]
}

proptest! {
    #[test]
    fn easing_curve_endpoints_are_exact(
        curve in sane_curve(),
        t in endpoint_time_f32(),
    ) {
        let value = curve.ease(t);
        if t <= 0.0 {
            prop_assert!(
                is_exact_zero(value),
                "curve={curve:?}, t={t}, value={value}"
            );
        } else {
            prop_assert!(t >= 1.0, "expected endpoint time, got {t}");
            prop_assert!(
                is_exact_one(value),
                "curve={curve:?}, t={t}, value={value}"
            );
        }
    }

    #[test]
    fn easing_curve_is_finite_on_unit_interval(
        curve in sane_curve(),
        t in unit_interval_f32(),
    ) {
        let value = curve.ease(t);
        prop_assert!(
            value.is_finite(),
            "curve={curve:?}, t={t}, value={value}"
        );
    }

    #[test]
    fn easing_curve_maps_non_finite_time_to_zero(
        curve in total_curve(),
        t in non_finite_f32(),
    ) {
        let value = curve.ease(t);
        prop_assert_eq!(value.to_bits(), 0.0_f32.to_bits(), "curve={:?}, t={}, value={}", curve, t, value);
    }

    #[test]
    fn threshold_curve_is_binary_and_clamps_threshold(
        threshold in any_f32(),
        t in prop_oneof![unit_interval_f32(), endpoint_time_f32()],
    ) {
        let curve = EasingCurve::Threshold(threshold);
        let value = curve.ease(t);
        let clamped_threshold = if threshold.is_finite() {
            threshold.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let clamped_t = t.clamp(0.0, 1.0);
        let expected = if clamped_t < clamped_threshold {
            0.0_f32
        } else {
            1.0_f32
        };
        prop_assert_eq!(value.to_bits(), expected.to_bits(), "threshold={}, t={}, value={}", threshold, t, value);
    }

    #[test]
    fn cubic_bezier_ease_endpoints_are_exact(
        points in any_cubic_points(),
        t in endpoint_time_f32(),
    ) {
        let [x1, y1, x2, y2] = points;
        let runtime = cubic_bezier_ease(x1, y1, x2, y2, t);
        let constant = cubic_bezier_ease_const(x1, y1, x2, y2, t);
        if t <= 0.0 {
            prop_assert_eq!(runtime.to_bits(), 0.0_f32.to_bits(), "runtime t={}, points={:?}, value={}", t, points, runtime);
            prop_assert_eq!(constant.to_bits(), 0.0_f32.to_bits(), "const t={}, points={:?}, value={}", t, points, constant);
        } else {
            prop_assert!(t >= 1.0, "expected endpoint time, got {t}");
            prop_assert_eq!(runtime.to_bits(), 1.0_f32.to_bits(), "runtime t={}, points={:?}, value={}", t, points, runtime);
            prop_assert_eq!(constant.to_bits(), 1.0_f32.to_bits(), "const t={}, points={:?}, value={}", t, points, constant);
        }
    }

    #[test]
    fn cubic_bezier_non_finite_time_follows_documented_guards(
        points in any_cubic_points(),
        t in non_finite_f32(),
    ) {
        let [x1, y1, x2, y2] = points;
        let runtime = cubic_bezier_ease(x1, y1, x2, y2, t);
        let constant = cubic_bezier_ease_const(x1, y1, x2, y2, t);
        prop_assert_eq!(runtime.to_bits(), 0.0_f32.to_bits(), "runtime t={}, points={:?}, value={}", t, points, runtime);
        if t.is_nan() || t.is_sign_negative() {
            prop_assert_eq!(constant.to_bits(), 0.0_f32.to_bits(), "const t={}, points={:?}, value={}", t, points, constant);
        } else {
            prop_assert_eq!(constant.to_bits(), 1.0_f32.to_bits(), "const t={}, points={:?}, value={}", t, points, constant);
        }
    }

    #[test]
    fn cubic_bezier_ease_is_finite_for_sane_controls(
        points in sane_cubic_points(),
        t in finite_f32(),
    ) {
        let [x1, y1, x2, y2] = points;
        let runtime = cubic_bezier_ease(x1, y1, x2, y2, t);
        let constant = cubic_bezier_ease_const(x1, y1, x2, y2, t);
        prop_assert!(
            runtime.is_finite(),
            "runtime t={t}, points={points:?}, value={runtime}"
        );
        prop_assert!(
            constant.is_finite(),
            "const t={t}, points={points:?}, value={constant}"
        );
    }

    #[test]
    fn cubic_bezier_const_matches_runtime_on_moderate_inputs(
        points in moderate_cubic_points(),
        t in unit_interval_f32(),
    ) {
        let [x1, y1, x2, y2] = points;
        let runtime = cubic_bezier_ease(x1, y1, x2, y2, t);
        let constant = cubic_bezier_ease_const(x1, y1, x2, y2, t);
        let difference = (runtime - constant).abs();
        prop_assert!(
            difference <= 1.0e-3_f32,
            "t={t}, points={points:?}, runtime={runtime}, const={constant}"
        );
    }

    #[test]
    fn spring_solution_invalid_parameters_return_initial_pair(
        params in prop_oneof![
            (invalid_positive_f32(), Just(1.0_f32), Just(10.0_f32)),
            (Just(1.0_f32), invalid_negative_f32(), Just(10.0_f32)),
            (Just(1.0_f32), Just(100.0_f32), non_finite_f32()),
        ],
        distance in any_f32(),
        velocity in any_f32(),
        time in any_f32(),
    ) {
        let (mass, stiffness, damping) = params;
        let (displacement, output_velocity) =
            spring_solution(mass, stiffness, damping, distance, velocity, time);
        prop_assert!(
            same_f32_or_both_nan(displacement, distance),
            "params={params:?}, distance={distance}, time={time}, out={displacement}"
        );
        prop_assert!(
            same_f32_or_both_nan(output_velocity, velocity),
            "params={params:?}, velocity={velocity}, time={time}, out={output_velocity}"
        );
    }

    #[test]
    fn spring_solution_clamps_time_to_zero(
        params in sane_spring_params(),
        distance in moderate_f32(),
        velocity in moderate_f32(),
        time in prop_oneof![
            non_finite_f32(),
            Just(-f32::from_bits(1)),
            Just(f32::MIN),
            -1.0e12_f32..=-1.0e-12_f32,
        ],
    ) {
        let (mass, stiffness, damping) = params;
        let at_zero = spring_solution(mass, stiffness, damping, distance, velocity, 0.0);
        let clamped = spring_solution(mass, stiffness, damping, distance, velocity, time);
        prop_assert!(
            same_f32_or_both_nan(clamped.0, at_zero.0),
            "params={params:?}, time={time}, clamped={}, at_zero={}",
            clamped.0,
            at_zero.0
        );
        prop_assert!(
            same_f32_or_both_nan(clamped.1, at_zero.1),
            "params={params:?}, time={time}, clamped={}, at_zero={}",
            clamped.1,
            at_zero.1
        );
    }

    #[test]
    fn spring_solution_is_finite_for_sane_inputs(
        params in sane_spring_params(),
        distance in moderate_f32(),
        velocity in moderate_f32(),
        time in prop_oneof![
            Just(0.0_f32),
            Just(-0.0_f32),
            Just(f32::from_bits(1)),
            0.0_f32..=100.0_f32,
        ],
    ) {
        let (mass, stiffness, damping) = params;
        let (displacement, output_velocity) =
            spring_solution(mass, stiffness, damping, distance, velocity, time);
        prop_assert!(
            displacement.is_finite(),
            "params={params:?}, distance={distance}, velocity={velocity}, time={time}, out={displacement}"
        );
        prop_assert!(
            output_velocity.is_finite(),
            "params={params:?}, distance={distance}, velocity={velocity}, time={time}, out={output_velocity}"
        );
    }

    #[test]
    fn spring_solution_at_zero_time_matches_initial_pair(
        params in preset_spring_params(),
        distance in moderate_f32(),
        velocity in moderate_f32(),
    ) {
        let (mass, stiffness, damping) = params;
        let (displacement, output_velocity) =
            spring_solution(mass, stiffness, damping, distance, velocity, 0.0);
        let tolerance = 1.0e-3_f32 * (1.0_f32 + distance.abs() + velocity.abs());
        prop_assert!(
            (displacement - distance).abs() <= tolerance,
            "params={params:?}, distance={distance}, displacement={displacement}"
        );
        prop_assert!(
            (output_velocity - velocity).abs() <= tolerance,
            "params={params:?}, velocity={velocity}, out={output_velocity}"
        );
    }

    #[test]
    fn move_towards_stays_between_current_and_target(
        current in finite_f32(),
        target in finite_f32(),
        max_delta in positive_finite_f32(),
    ) {
        let result = move_towards(current, target, max_delta);
        let (low, high) = if current <= target {
            (current, target)
        } else {
            (target, current)
        };
        prop_assert!(
            result.is_finite(),
            "current={current}, target={target}, max_delta={max_delta}, result={result}"
        );
        prop_assert!(
            (low..=high).contains(&result),
            "current={current}, target={target}, max_delta={max_delta}, result={result}, bounds=[{low}, {high}]"
        );
    }

    #[test]
    fn move_towards_reaches_target_within_delta(case in reachable_move_case()) {
        let (current, target, max_delta) = case;
        let result = move_towards(current, target, max_delta);
        prop_assert_eq!(result.to_bits(), target.to_bits(), "current={}, target={}, max_delta={}, result={}", current, target, max_delta, result);
    }

    #[test]
    fn move_towards_snaps_to_non_finite_targets(
        current in finite_f32(),
        target in non_finite_f32(),
        max_delta in positive_finite_f32(),
    ) {
        let result = move_towards(current, target, max_delta);
        if target.is_nan() {
            prop_assert!(
                result.is_nan(),
                "current={current}, target={target}, max_delta={max_delta}, result={result}"
            );
        } else {
            prop_assert_eq!(result.to_bits(), target.to_bits(), "current={}, target={}, max_delta={}, result={}", current, target, max_delta, result);
        }
    }

    #[test]
    fn move_towards_snaps_when_delta_overflows(
        scale_a in 1.0_f32..=1.5_f32,
        scale_b in 1.0_f32..=1.5_f32,
        max_delta in positive_finite_f32(),
    ) {
        let current = f32::MAX / scale_a;
        let target = f32::MIN / scale_b;
        let delta = target - current;
        prop_assert!(
            !delta.is_finite(),
            "expected overflowing delta, current={current}, target={target}, delta={delta}"
        );
        let result = move_towards(current, target, max_delta);
        prop_assert_eq!(result.to_bits(), target.to_bits(), "current={}, target={}, max_delta={}, result={}", current, target, max_delta, result);
    }

    #[test]
    fn lerp_equal_endpoints_match_value(
        value in finite_f32(),
        t in finite_f32(),
    ) {
        let result = lerp(value, value, t);
        prop_assert!(
            is_exact_zero(result - value),
            "value={value}, t={t}, result={result}"
        );
    }

    #[test]
    fn lerp_at_zero_fraction_preserves_start(
        start in sane_lerp_f32(),
        end in sane_lerp_f32(),
        fraction in prop_oneof![Just(0.0_f32), Just(-0.0_f32)],
    ) {
        let result = lerp(start, end, fraction);
        prop_assert!(
            is_exact_zero(result - start),
            "start={start}, end={end}, fraction={fraction}, result={result}"
        );
    }

    #[test]
    fn lerp_one_fraction_is_close_to_end(
        start in sane_lerp_f32(),
        end in sane_lerp_f32(),
    ) {
        let result = lerp(start, end, 1.0);
        let tolerance = 1.0e-4_f32 * (1.0_f32 + start.abs() + end.abs());
        prop_assert!(
            result.is_finite(),
            "start={start}, end={end}, result={result}"
        );
        prop_assert!(
            (result - end).abs() <= tolerance,
            "start={start}, end={end}, result={result}, tolerance={tolerance}"
        );
    }

    #[test]
    fn lerp_unit_fraction_stays_between_and_is_monotonic(
        start in sane_lerp_f32(),
        end in sane_lerp_f32(),
        fractions in (unit_interval_f32(), unit_interval_f32())
            .prop_map(|(a, b)| if a <= b { (a, b) } else { (b, a) }),
    ) {
        let (low_fraction, high_fraction) = fractions;
        let at_low = lerp(start, end, low_fraction);
        let at_high = lerp(start, end, high_fraction);
        prop_assert!(
            at_low.is_finite() && at_high.is_finite(),
            "start={start}, end={end}, at_low={at_low}, at_high={at_high}"
        );
        let low_value = start.min(end);
        let high_value = start.max(end);
        let tolerance = 1.0e-4_f32 * (1.0_f32 + start.abs() + end.abs());
        prop_assert!(
            (low_value - tolerance..=high_value + tolerance).contains(&at_low),
            "start={start}, end={end}, fraction={low_fraction}, value={at_low}"
        );
        prop_assert!(
            (low_value - tolerance..=high_value + tolerance).contains(&at_high),
            "start={start}, end={end}, fraction={high_fraction}, value={at_high}"
        );
        if start <= end {
            prop_assert!(
                at_low <= at_high,
                "start={start}, end={end}, low={low_fraction}, high={high_fraction}, at_low={at_low}, at_high={at_high}"
            );
        } else {
            prop_assert!(
                at_low >= at_high,
                "start={start}, end={end}, low={low_fraction}, high={high_fraction}, at_low={at_low}, at_high={at_high}"
            );
        }
    }
}
