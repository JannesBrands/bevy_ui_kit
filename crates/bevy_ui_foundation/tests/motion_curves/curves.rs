//! Curves tests, split from `motion_curves`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::assert_is_empty,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::unreadable_literal,
    clippy::explicit_iter_loop,
    clippy::float_cmp
)]

use bevy::color::Color;
use bevy::ui::Node;
use bevy_ui_foundation::motion::{
    ColorTween, MotionDriver, ReducedMotionStyle, Tween, TweenAnimationState,
};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    AnimatedBoxState, AnimatedOpacityState, TimedColor, TimedCurve, UiOpacity,
};

use super::common::px;
use super::{CompletionLog, motion_test_app};

#[test]
fn easing_curves_are_monotone_with_exact_endpoints() {
    let curves = [
        EasingCurve::Linear,
        EasingCurve::EaseIn,
        EasingCurve::EaseOut,
        EasingCurve::EaseInOut,
        EasingCurve::Emphasized,
    ];

    for curve in curves {
        assert!(curve.ease(0.0).abs() < 1e-6, "{curve:?} start");
        assert!((curve.ease(1.0) - 1.0).abs() < 1e-6, "{curve:?} end");
        assert_eq!(curve.ease(f32::NAN), 0.0);

        let mut previous = 0.0_f32;
        for step in 0..=20 {
            let t = step as f32 / 20.0;
            let value = curve.ease(t);
            assert!(value.is_finite(), "{curve:?} at {t}");
            assert!(
                (-1e-6..=1.0 + 1e-6).contains(&value),
                "{curve:?} at {t} left 0..1: {value}"
            );
            assert!(
                value + 1e-6 >= previous,
                "{curve:?} decreased at t={t}: {value} < {previous}"
            );
            previous = value;
        }
    }

    // Flutter curve ordering at the midpoint.
    assert!(EasingCurve::EaseIn.ease(0.5) < 0.5);
    assert!(EasingCurve::EaseOut.ease(0.5) > 0.5);
    assert!((EasingCurve::Linear.ease(0.5) - 0.5).abs() < 1e-6);
}

#[test]
fn timed_curve_is_frame_rate_independent_and_flags_completion() {
    let mut curve = TimedCurve::new(0.0, 100.0, 1.0, EasingCurve::Linear);
    assert!(!curve.is_complete());
    assert!(curve.step(0.25, false));
    assert!((curve.value() - 25.0).abs() < 1e-4);

    // The same elapsed time reached through one big step is identical.
    let mut one_step = TimedCurve::new(0.0, 100.0, 1.0, EasingCurve::Linear);
    let _ = one_step.step(0.25, false);
    assert!((one_step.value() - curve.value()).abs() < 1e-6);

    // Emphasized easing still reaches the exact target and completes once.
    let _ = curve.step(0.75, false);
    assert!(curve.is_complete());
    assert!((curve.value() - 100.0).abs() < 1e-4);

    // Retargeting restarts from the current value without jumping.
    curve.set_target(50.0);
    assert!(!curve.is_complete());
    assert!((curve.from - 100.0).abs() < 1e-4);
    assert!((curve.value() - 100.0).abs() < 1e-4);

    // EaseOut is ahead of linear halfway through.
    let mut eased = TimedCurve::new(0.0, 100.0, 1.0, EasingCurve::EaseOut);
    let _ = eased.step(0.5, false);
    assert!(eased.value() > 50.0 && eased.value() <= 100.0);
}

#[test]
fn timed_curve_snaps_under_reduced_motion_and_zero_duration() {
    let mut curve = TimedCurve::new(0.0, 10.0, 1.0, EasingCurve::Emphasized);
    let _ = curve.step(0.0, true);
    assert!(curve.is_complete());
    assert!((curve.value() - 10.0).abs() < 1e-6);

    let instant = TimedCurve::new(4.0, 8.0, 0.0, EasingCurve::Linear);
    assert!(instant.is_complete());
    assert!((instant.value() - 8.0).abs() < 1e-6);
}

#[test]
fn timed_color_interpolates_in_srgb() {
    let mut color = TimedColor::new(Color::BLACK, Color::WHITE, 1.0, EasingCurve::Linear);
    assert!(!color.is_complete());
    let _ = color.step(0.5, false);
    let value = color.value().to_srgba();
    assert!((value.red - 0.5).abs() < 1e-3);
    assert!((value.alpha - 1.0).abs() < 1e-3);

    let _ = color.step(0.5, false);
    assert!(color.is_complete());
    let value = color.value().to_srgba();
    assert!((value.red - 1.0).abs() < 1e-3);
}

#[test]
fn spring_setters_clear_timed_curves() {
    let mut state = AnimatedBoxState::default();
    state.set_timed_size(100.0, 100.0, 1.0, EasingCurve::Linear);
    assert!(state.width_timed.is_some());

    state.set_target_size(20.0, 20.0);
    assert!(state.width_timed.is_none());
    assert!(state.height_timed.is_none());
    assert!(state.width.is_some());
}

#[test]
fn tween_helpers_match_flutter_transform_semantics() {
    let tween = Tween::new(10.0, 20.0);
    assert!((tween.transform(0.0) - 10.0).abs() < 1e-6);
    assert!((tween.transform(0.5) - 15.0).abs() < 1e-6);
    assert!((tween.transform(1.0) - 20.0).abs() < 1e-6);
    assert!((tween.transform(f32::NAN) - 10.0).abs() < 1e-6);

    let reversed = tween.reversed();
    assert!((reversed.transform(0.25) - 17.5).abs() < 1e-6);

    let eased = tween.evaluate(EasingCurve::EaseOut, 0.5);
    let expected = tween.transform(EasingCurve::EaseOut.ease(0.5));
    assert!((eased - expected).abs() < 1e-6);

    let color = ColorTween::new(Color::BLACK, Color::WHITE);
    assert!((color.transform(0.0).to_srgba().red - 0.0).abs() < 1e-4);
    assert!((color.transform(1.0).to_srgba().red - 1.0).abs() < 1e-4);
    let mid = color.transform(0.5).to_srgba();
    assert!((mid.red - 0.5).abs() < 1e-3);
    assert!((mid.green - 0.5).abs() < 1e-3);
    assert!((mid.blue - 0.5).abs() < 1e-3);
}

#[test]
fn flutter_curve_constants_match_reference_values() {
    // Reference midpoints computed from the exact Flutter Cubic control
    // points in curves.dart (tolerance covers solver precision only).
    let near = |actual: f32, expected: f32| (actual - expected).abs() < 1e-3;
    assert!(
        near(EasingCurve::Ease.ease(0.5), 0.8024),
        "{}",
        EasingCurve::Ease.ease(0.5)
    );
    assert!(
        near(EasingCurve::FastOutSlowIn.ease(0.5), 0.7756),
        "{}",
        EasingCurve::FastOutSlowIn.ease(0.5)
    );
    assert!(
        near(EasingCurve::EaseInOutCubic.ease(0.5), 0.5169),
        "{}",
        EasingCurve::EaseInOutCubic.ease(0.5)
    );
    assert!(
        near(EasingCurve::EaseOutCubic.ease(0.5), 0.8751),
        "{}",
        EasingCurve::EaseOutCubic.ease(0.5)
    );
    assert!(
        near(EasingCurve::EaseInCubic.ease(0.5), 0.1453),
        "{}",
        EasingCurve::EaseInCubic.ease(0.5)
    );

    // Arbitrary cubic matches the named constant built from the same points.
    assert!(near(
        EasingCurve::Cubic([0.25, 0.1, 0.25, 1.0]).ease(0.5),
        EasingCurve::Ease.ease(0.5)
    ));
    assert_eq!(
        EasingCurve::cubic_bezier(0.4, 0.0, 0.2, 1.0).cubic_points(),
        EasingCurve::FastOutSlowIn.cubic_points()
    );

    // Decelerate is evaluated directly: 1 - (1 - t)^2.
    assert!((EasingCurve::Decelerate.ease(0.5) - 0.75).abs() < 1e-6);
    assert!((EasingCurve::Decelerate.ease(0.25) - 0.4375).abs() < 1e-6);

    // EaseOutBack overshoots above 1 mid-way, then settles exactly at 1.
    let peak = (0..=100)
        .map(|i| EasingCurve::EaseOutBack.ease(i as f32 / 100.0))
        .fold(f32::MIN, f32::max);
    assert!(peak > 1.05, "easeOutBack peak {peak}");
    assert!((EasingCurve::EaseOutBack.ease(1.0) - 1.0).abs() < 1e-6);
    // EaseInBack undershoots below 0 mid-way.
    let trough = (0..=100)
        .map(|i| EasingCurve::EaseInBack.ease(i as f32 / 100.0))
        .fold(f32::MAX, f32::min);
    assert!(trough < 0.0, "easeInBack trough {trough}");
}

#[test]
fn emphasized_cubic_is_three_point_through_flutter_midpoint() {
    // Flutter's easeInOutCubicEmphasized passes through (0.166666, 0.4).
    let mid = EasingCurve::EmphasizedCubic.ease(0.166666);
    assert!((mid - 0.4).abs() < 1e-3, "midpoint value {mid}");
    assert!(
        (EasingCurve::EmphasizedCubic.ease(0.5) - 0.9506).abs() < 1e-3,
        "{}",
        EasingCurve::EmphasizedCubic.ease(0.5)
    );
    assert!(EasingCurve::EmphasizedCubic.ease(0.0).abs() < 1e-6);
    assert!((EasingCurve::EmphasizedCubic.ease(1.0) - 1.0).abs() < 1e-6);

    // The legacy Emphasized variant is the M3 standard easing, a different
    // (single-cubic) curve from the Flutter three-point one.
    assert!((EasingCurve::Emphasized.ease(0.5) - 0.8778).abs() < 1e-3);
    assert_eq!(
        EasingCurve::Emphasized.cubic_points(),
        Some([0.2, 0.0, 0.0, 1.0])
    );
    assert_eq!(EasingCurve::EmphasizedCubic.cubic_points(), None);

    // Cupertino's fastEaseInToSlowEaseOut passes through (0.198, 0.541).
    let cupertino_mid = EasingCurve::FastEaseInToSlowEaseOut.ease(0.198);
    assert!(
        (cupertino_mid - 0.541).abs() < 1e-3,
        "cupertino midpoint {cupertino_mid}"
    );
}

#[test]
fn interval_flipped_split_and_threshold_match_flutter() {
    // Interval clamps outside [begin, end] and eases inside.
    let interval =
        EasingCurve::try_interval(0.25, 0.75, EasingCurve::EaseInOut).expect("cubic inner");
    assert!(interval.ease(0.0).abs() < 1e-6);
    assert!(interval.ease(0.1).abs() < 1e-6);
    assert!(interval.ease(0.25).abs() < 1e-6);
    assert!((interval.ease(0.5) - 0.5).abs() < 1e-3);
    assert!((interval.ease(0.75) - 1.0).abs() < 1e-6);
    assert!((interval.ease(1.0) - 1.0).abs() < 1e-6);

    let linear_interval = EasingCurve::Interval {
        begin: 0.2,
        end: 0.6,
        inner: [0.0, 0.0, 1.0, 1.0],
    };
    assert!((linear_interval.ease(0.4) - 0.5).abs() < 1e-3);

    // Flipped inverts: flipped easeIn is exactly easeOut.
    let flipped = EasingCurve::EaseIn
        .try_flipped()
        .expect("cubic flips exactly");
    assert!(
        (flipped.ease(0.25) - EasingCurve::EaseOut.ease(0.25)).abs() < 1e-3,
        "{} vs {}",
        flipped.ease(0.25),
        EasingCurve::EaseOut.ease(0.25)
    );
    assert!(flipped.ease(0.0).abs() < 1e-6);
    assert!((flipped.ease(1.0) - 1.0).abs() < 1e-6);
    // Double flip returns the original cubic.
    assert_eq!(
        flipped.try_flipped().expect("cubic flips exactly"),
        EasingCurve::Cubic([0.42, 0.0, 1.0, 1.0])
    );
    // Flipped decelerate is t^2.
    assert!(
        (EasingCurve::Decelerate
            .try_flipped()
            .expect("cubic flips exactly")
            .ease(0.5)
            - 0.25)
            .abs()
            < 1e-3
    );

    // Split: linear first half, easeOut second half.
    let split = EasingCurve::try_split(0.5, EasingCurve::Linear, EasingCurve::EaseOut)
        .expect("cubic inners");
    assert!((split.ease(0.25) - 0.25).abs() < 1e-3);
    assert!((split.ease(0.5) - 0.5).abs() < 1e-6);
    assert!(split.ease(0.75) > 0.75, "{}", split.ease(0.75));
    assert!((split.ease(1.0) - 1.0).abs() < 1e-6);

    // Threshold is a step at the threshold.
    let threshold = EasingCurve::Threshold(0.3);
    assert!(threshold.ease(0.0).abs() < 1e-6);
    assert!(threshold.ease(0.29).abs() < 1e-6);
    assert!((threshold.ease(0.3) - 1.0).abs() < 1e-6);
    assert!((threshold.ease(1.0) - 1.0).abs() < 1e-6);

    // Cubic representability.
    assert_eq!(
        EasingCurve::Decelerate.cubic_points(),
        Some([1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 1.0])
    );
    assert_eq!(EasingCurve::Threshold(0.5).cubic_points(), None);
}

#[test]
fn settled_timed_transition_emits_completion_exactly_once() {
    // Settled early-out guard: once the timed curve completed, the
    // per-frame steps must not re-emit `AnimatedPrimitiveCompleted`
    // or move the value — the completion edge fires exactly once.
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = commands
            .spawn((AnimatedOpacityState::default(), UiOpacity(1.0)))
            .id();
        app.world_mut().flush();
        entity
    };
    app.update();
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_timed(0.25, 0.2, EasingCurve::Linear);
    for _ in 0..5 {
        app.update();
    }
    let log = app.world().resource::<CompletionLog>();
    assert_eq!(
        log.events.iter().filter(|event| **event == entity).count(),
        1,
        "completion must fire exactly once: {:?}",
        log.events
    );
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!((opacity - 0.25).abs() < 1e-3, "settled opacity {opacity}");
}

#[test]
#[allow(
    deprecated,
    reason = "pinning the deprecated control_points placeholder for one minor (return type kept for compatibility)"
)]
fn deprecated_control_points_placeholder_is_linear_for_non_cubic_curves() {
    // Characterization of the deprecated legacy surface: curves
    // without a single-cubic form report the linear placeholder
    // instead of failing; `cubic_points` is the exact test.
    let split = EasingCurve::try_split(0.5, EasingCurve::Linear, EasingCurve::EaseOut)
        .expect("cubic inners");
    assert_eq!(split.control_points(), (0.0, 0.0, 1.0, 1.0));
    assert_eq!(split.cubic_points(), None);
}

#[test]
fn proportional_retarget_scales_duration_by_remaining_distance() {
    // Half-way back to 0 takes half the full duration.
    let mut curve = TimedCurve::new(0.0, 100.0, 1.0, EasingCurve::Linear);
    let _ = curve.step(0.5, false);
    assert!((curve.value() - 50.0).abs() < 1e-4);
    curve.set_target_proportional(0.0);
    assert!(
        (curve.duration_secs - 0.5).abs() < 1e-6,
        "{}",
        curve.duration_secs
    );
    assert!((curve.from - 50.0).abs() < 1e-4);
    let _ = curve.step(0.25, false);
    assert!((curve.value() - 25.0).abs() < 1e-3);
    let _ = curve.step(0.25, false);
    assert!(curve.is_complete());
    assert!(curve.value().abs() < 1e-4);

    // Overshooting the original range scales the duration up proportionally.
    let mut curve = TimedCurve::new(0.0, 100.0, 2.0, EasingCurve::Linear);
    let _ = curve.step(1.0, false);
    curve.set_target_proportional(200.0);
    assert!(
        (curve.duration_secs - 3.0).abs() < 1e-5,
        "{}",
        curve.duration_secs
    );

    // Explicit full duration on a settled curve keeps its range.
    let mut settled = TimedCurve::new(0.0, 100.0, 1.0, EasingCurve::Linear);
    let _ = settled.step(1.0, false);
    settled.retarget_with_remaining(50.0, 2.0);
    assert!(
        (settled.duration_secs - 1.0).abs() < 1e-6,
        "{}",
        settled.duration_secs
    );
    assert!((settled.from - 100.0).abs() < 1e-4);
    assert!((settled.to - 50.0).abs() < 1e-6);

    // Colour proportional retarget uses the max channel ratio.
    let mut color = TimedColor::new(Color::BLACK, Color::WHITE, 1.0, EasingCurve::Linear);
    let _ = color.step(0.5, false);
    color.set_target_proportional(Color::BLACK);
    assert!(
        (color.duration_secs - 0.5).abs() < 1e-6,
        "{}",
        color.duration_secs
    );
    let _ = color.step(0.5, false);
    assert!(color.is_complete());
    assert!(color.value().to_srgba().red.abs() < 1e-3);
}

#[test]
fn same_target_retarget_does_not_restart_timed_curves() {
    // Opacity state: re-setting the same target mid-flight is a no-op.
    let mut opacity = AnimatedOpacityState::default();
    opacity.set_timed(0.0, 1.0, EasingCurve::Linear);
    opacity.timed.as_mut().unwrap().elapsed_secs = 0.3;
    opacity.set_timed(0.0, 9.0, EasingCurve::EaseIn);
    let timed = opacity.timed.as_ref().unwrap();
    assert!(
        (timed.elapsed_secs - 0.3).abs() < 1e-6,
        "restarted: {}",
        timed.elapsed_secs
    );
    assert!((timed.duration_secs - 1.0).abs() < 1e-6);
    assert_eq!(timed.curve, EasingCurve::Linear);

    // A different target does restart from the rendered value.
    opacity.set_timed(0.5, 1.0, EasingCurve::Linear);
    let timed = opacity.timed.as_ref().unwrap();
    assert!(timed.elapsed_secs.abs() < 1e-6);
    assert!((timed.to - 0.5).abs() < 1e-6);

    assert!(TimedCurve::new(0.0, 1.0, 1.0, EasingCurve::Linear).targets_same(1.0));
    assert!(!TimedCurve::new(0.0, 1.0, 1.0, EasingCurve::Linear).targets_same(0.5));
}

#[test]
fn builder_timed_config_drives_spring_setters_and_fires_once() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedBox::new(0.2)
            .size_px(40.0, 40.0)
            .curve(EasingCurve::Linear)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update(); // consume the zero-delta baseline

    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedBoxState>()
        .unwrap()
        .set_target_size(80.0, 80.0);

    app.update(); // 100 ms: half-way, timed (not spring) path
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert!(
        (px(node.width) - 60.0).abs() < 1e-3,
        "width {}",
        px(node.width)
    );
    assert!(app.world().resource::<CompletionLog>().events.is_empty());

    app.update(); // 200 ms: complete
    let node = app.world().entity(entity).get::<Node>().unwrap();
    assert!((px(node.width) - 80.0).abs() < 1e-3);
    let count = app
        .world()
        .resource::<CompletionLog>()
        .events
        .iter()
        .filter(|&&event| event == entity)
        .count();
    assert_eq!(count, 1, "multi-property transition must fire exactly once");

    // Further frames do not re-fire.
    app.update();
    let count = app
        .world()
        .resource::<CompletionLog>()
        .events
        .iter()
        .filter(|&&event| event == entity)
        .count();
    assert_eq!(count, 1);
}

#[test]
fn builder_on_end_false_suppresses_completion_event() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedOpacity::new(1.0, 0.2)
            .curve(EasingCurve::Linear)
            .on_end(false)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_target(0.0);
    app.update();
    app.update();
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!(opacity.abs() < 1e-3, "opacity {opacity}");
    assert!(
        !app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity),
        "on_end(false) must suppress the completion event"
    );
}

#[test]
fn tween_animation_builder_advances_and_guards_same_end() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = TweenAnimationBuilder::new(0.0, 10.0, 0.2, EasingCurve::Linear)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update(); // baseline (delta 0)

    app.update(); // 100 ms of 200 ms
    let value = app
        .world()
        .entity(entity)
        .get::<TweenAnimationState>()
        .unwrap()
        .value();
    assert!((value - 5.0).abs() < 1e-3, "value {value}");

    app.update(); // complete
    let state = app
        .world()
        .entity(entity)
        .get::<TweenAnimationState>()
        .unwrap();
    assert!((state.value() - 10.0).abs() < 1e-3);
    assert!(state.timed.is_complete());
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity)
    );

    // Same-end retarget does not restart.
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<TweenAnimationState>()
        .unwrap()
        .set_end(10.0);
    let state = app
        .world()
        .entity(entity)
        .get::<TweenAnimationState>()
        .unwrap();
    assert!(state.timed.is_complete(), "same end must not restart");
}

/// WP-1 (ANIM-02): under reduced motion the default `Scale` style runs
/// timed transitions at dt x20 (Flutter's 0.05 duration scale,
/// `animation/animation_controller.dart:651`), while the explicit
/// `Snap` opt-in still completes instantly. The step systems wire the
/// `UiMotionConfig` style through every domain, not only controllers.
#[test]
fn reduced_motion_scale_runs_timed_at_twenty_times_and_snap_stays_instant() {
    // Flutter reference: duration scale 0.05 at
    // `animation/animation_controller.dart:651` (dt x20).
    let mut app = motion_test_app();
    app.world_mut()
        .resource_mut::<UiMotionConfig>()
        .reduced_motion = true;
    assert_eq!(
        app.world()
            .resource::<UiMotionConfig>()
            .reduced_motion_style,
        ReducedMotionStyle::Scale,
        "Scale is the WP-1 default"
    );
    let entity = {
        let mut commands = app.world_mut().commands();
        // Duration-first builder (10 s), default linear curve.
        let entity = AnimatedOpacity::new(0.0, 10.0).spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update(); // baseline
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_target(1.0);

    // One 100 ms frame at dt x20 = 2 s of a 10 s linear run: 0.2.
    app.update();
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!(
        (opacity - 0.2).abs() < 1e-3,
        "Scale halfway semantics: {opacity}"
    );
    assert!(app.world().resource::<CompletionLog>().events.is_empty());

    // Four more scaled frames (2 s each) finish the 10 s run.
    for _ in 0..4 {
        app.update();
    }
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!((opacity - 1.0).abs() < 1e-3, "completed: {opacity}");
    assert!(
        app.world()
            .resource::<CompletionLog>()
            .events
            .contains(&entity),
        "scaled completion must emit once"
    );

    // Snap opt-in: the same 10 s transition completes in a single frame.
    let mut app = motion_test_app();
    app.world_mut()
        .resource_mut::<UiMotionConfig>()
        .set_reduced_motion_style(ReducedMotionStyle::Snap);
    app.world_mut()
        .resource_mut::<UiMotionConfig>()
        .reduced_motion = true;
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedOpacity::new(0.0, 10.0).spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update(); // baseline
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_target(1.0);
    app.update();
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!(
        (opacity - 1.0).abs() < 1e-3,
        "Snap completes instantly: {opacity}"
    );
}

/// WP-1 (ANIM-01): `on_end(false)` is a pure emission flag. Without a
/// duration it must not install a timed config (the former 0 s
/// `TimedConfig` flipped spring builders to instant timed behaviour);
/// the selected driver is unchanged.
#[test]
fn on_end_flag_never_changes_the_driver() {
    let mut app = motion_test_app();
    let description = SpringDescription::with_duration_and_bounce(0.4, 0.25);
    let (spring_entity, timed_entity) = {
        let mut commands = app.world_mut().commands();
        let spring = AnimatedOpacity::new_spring(0.5, description)
            .on_end(false)
            .spawn_into(&mut commands, None);
        let timed = AnimatedOpacity::new(0.5, 0.75)
            .curve(EasingCurve::EaseOut)
            .on_end(false)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (spring, timed)
    };

    let spring_state = app
        .world()
        .entity(spring_entity)
        .get::<AnimatedOpacityState>()
        .unwrap();
    assert_eq!(
        spring_state.driver,
        MotionDriver::Spring(description),
        "on_end(false) must leave the spring driver untouched"
    );
    assert!(!spring_state.emit_on_end);
    assert!(spring_state.timed.is_none(), "no timed curve installed");

    let timed_state = app
        .world()
        .entity(timed_entity)
        .get::<AnimatedOpacityState>()
        .unwrap();
    assert_eq!(
        timed_state.driver,
        MotionDriver::timed(0.75, EasingCurve::EaseOut),
        "on_end(false) must leave the timed driver untouched"
    );
    assert!(!timed_state.emit_on_end);

    // The box builder shares the same flag/driver split.
    let box_entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedBox::new_spring(description)
            .on_end(false)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let box_state = app
        .world()
        .entity(box_entity)
        .get::<AnimatedBoxState>()
        .unwrap();
    assert_eq!(box_state.driver, MotionDriver::Spring(description));
    assert!(!box_state.emit_on_end);
}

/// WP-1 parity diff (ANIM-01): the duration-first default curve is
/// linear and a mid-flight retarget never overshoots the `[0, 1]`
/// opacity range (the former invented spring default overshot).
/// Flutter reference: `curve = Curves.linear` default and required
/// `duration` (`widgets/implicit_animations.dart:288-289`).
#[test]
fn animated_opacity_default_linear_retarget_never_overshoots() {
    let mut app = motion_test_app();
    let entity = {
        let mut commands = app.world_mut().commands();
        let entity = AnimatedOpacity::new(0.0, 1.0).spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update(); // baseline
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_target(1.0);

    let mut previous = 0.0_f32;
    for tick in 1..=5 {
        app.update(); // 100 ms ticks of the 1 s linear run
        let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
        assert!(
            (-1e-4..=1.0 + 1e-4).contains(&opacity),
            "tick {tick}: overshoot past [0, 1]: {opacity}"
        );
        assert!(
            opacity + 1e-6 >= previous,
            "tick {tick}: linear run must be monotone: {opacity} < {previous}"
        );
        previous = opacity;
    }
    // Halfway through a linear 1 s run the value is exactly 0.5.
    assert!((previous - 0.5).abs() < 1e-3, "linear halfway: {previous}");

    // Retarget mid-flight back to 0: still inside [0, 1] every frame.
    app.world_mut()
        .entity_mut(entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_target(0.0);
    for tick in 1..=12 {
        app.update();
        let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
        assert!(
            (-1e-4..=1.0 + 1e-4).contains(&opacity),
            "retarget tick {tick}: overshoot: {opacity}"
        );
    }
    let opacity = app.world().entity(entity).get::<UiOpacity>().unwrap().0;
    assert!(opacity.abs() < 1e-3, "retarget settles at 0: {opacity}");
}
