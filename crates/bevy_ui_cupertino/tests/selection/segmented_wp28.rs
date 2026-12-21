//! Wave 28 / WP-28-1 segmented-quality tests: CUP-16 intrinsic
//! `flex_grow: 0` bases, CUP-17 Flutter clamp widths written back as
//! `flex_basis`, CUP-19 auto/min height + scaled line height, CUP-61
//! spring velocity reset + `TweenSequence` momentary pulse, and CUP-62
//! full 412 ms separator fades.
#![allow(clippy::suboptimal_flops)]
#![allow(clippy::module_name_repetitions)]

use std::time::Duration;

use bevy::app::App;
use bevy::math::Vec2;
use bevy::text::{FontSize, LineHeight, TextFont};
use bevy::ui::{ComputedNode, Val};

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSegmentedControl, CupertinoSlidingSegmentedControl,
    CupertinoSlidingSegmentedControlState, SLIDING_SEGMENTED_ANIMATION_SECS,
    SLIDING_SEGMENTED_DEFAULT_WIDTH_DP, SLIDING_SEGMENTED_FONT_DP,
    SLIDING_SEGMENTED_MIN_PADDING_DP, sliding_segment_momentary_pulse,
};
use bevy_ui_cupertino::foundation::motion::EasingCurve;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{node, selection_test_app, spawn_widget, tick};
use super::{child_with, press, release_at};

fn approx(actual: f32, expected: f32, tolerance: f32, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: actual {actual}, expected {expected}"
    );
}

fn fake_root_layout(app: &mut App, control: bevy::ecs::entity::Entity, width: f32, height: f32) {
    app.world_mut().entity_mut(control).insert(ComputedNode {
        size: Vec2::new(width, height),
        inverse_scale_factor: 1.0,
        ..ComputedNode::default()
    });
}

fn sliding_three_item(app: &mut App) -> bevy::ecs::entity::Entity {
    spawn_widget(app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B"), (30, "C")], Some(10))
            .width(176.0)
            .spawn(commands, parent, theme)
    })
}

// ── CUP-16: intrinsic basis + flex_grow: 0 ─────────────────────────────

#[test]
fn classic_segments_spawn_with_intrinsic_flex_basis_and_no_grow() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
            .spawn(commands, parent, theme)
    });
    let font_size = app
        .world()
        .resource::<CupertinoThemeData>()
        .text_theme
        .text
        .font_size;
    // Flutter `_calculateChildSize` gives every segment the widest
    // label intrinsic width ("Three" = 5 characters) plus the audit
    // fix's 8 dp inset on each side.
    let widest_intrinsic = 5.0 * font_size * 0.55 + 16.0;
    assert_eq!(node(&app, control).width, Val::Auto);
    for value in 0..3 {
        let segment = child_with(&app, control, CupertinoControlPart::Segment(value));
        let segment_node = node(&app, segment);
        assert_eq!(segment_node.flex_grow, 0.0);
        let Val::Px(basis) = segment_node.flex_basis else {
            panic!("segment {value} basis must be px");
        };
        approx(basis, widest_intrinsic, 1e-4, "classic intrinsic basis");
    }
}

#[test]
fn sliding_auto_width_uses_widest_intrinsic_basis_and_no_flex_grow() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "BBB"), (30, "C")], Some(10))
            .spawn(commands, parent, theme)
    });
    // Flutter `_getMaxChildWidth` for loose constraints: the widest
    // child intrinsic (3 chars × 13 × 0.55) plus 2 × 10 dp minimum
    // padding, capped at the available share.
    let widest_intrinsic = 2.0f32.mul_add(
        SLIDING_SEGMENTED_MIN_PADDING_DP,
        3.0 * SLIDING_SEGMENTED_FONT_DP * 0.55,
    );
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert!(!state.width_is_tight);
    assert_eq!(state.width, SLIDING_SEGMENTED_DEFAULT_WIDTH_DP);
    for (index, value) in [10_u32, 20, 30].into_iter().enumerate() {
        approx(
            state.segment_width_at(index),
            widest_intrinsic,
            1e-4,
            "sliding equal intrinsic share",
        );
        let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(value));
        let segment_node = node(&app, segment);
        assert_eq!(segment_node.flex_grow, 0.0);
        let Val::Px(basis) = segment_node.flex_basis else {
            panic!("sliding segment {value} basis must be px");
        };
        approx(basis, widest_intrinsic, 1e-4, "sliding intrinsic basis");
    }
    // CUP-19: the root is an auto-height row with the 32 dp floor.
    assert_eq!(node(&app, control).height, Val::Auto);
    assert_eq!(node(&app, control).min_height, Val::Px(32.0));
}

// ── CUP-17: proportional Flutter clamp formula + basis write-back ─────

#[test]
fn sliding_proportional_widths_follow_flutter_clamp_formula() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "BB"), (30, "CCC")], Some(10))
            .proportional_width(true)
            .spawn(commands, parent, theme)
    });
    let mut state = app
        .world_mut()
        .get_mut::<CupertinoSlidingSegmentedControlState>(control)
        .expect("sliding state");
    state.label_widths = vec![40.0, 80.0, 120.0];
    // totalWidth = 240; totalSeparatorWidth = 2; padding = 6.
    // Loose 400 dp: allowedMin = 0, allowedMax = 392;
    // clamp(240, 0, 392) / 240 = 1 -> no upscale (Flutter clamp).
    state.width_is_tight = false;
    state.width = 400.0;
    approx(state.segment_width_at(0), 40.0, 1e-4, "loose seg 0");
    approx(state.segment_width_at(1), 80.0, 1e-4, "loose seg 1");
    approx(state.segment_width_at(2), 120.0, 1e-4, "loose seg 2");

    // Tight 400 dp: allowedMin = allowedMax = 392;
    // scale = 392 / 240.
    state.width_is_tight = true;
    let scale = 392.0 / 240.0;
    approx(
        state.segment_width_at(0),
        40.0 * scale,
        1e-4,
        "tight 400 seg 0",
    );
    approx(
        state.segment_width_at(1),
        80.0 * scale,
        1e-4,
        "tight 400 seg 1",
    );
    approx(
        state.segment_width_at(2),
        120.0 * scale,
        1e-4,
        "tight 400 seg 2",
    );

    // Tight 80 dp: allowed = 80 - 6 - 2 = 72; scale = 72 / 240 = 0.3.
    state.width = 80.0;
    approx(state.segment_width_at(0), 12.0, 1e-4, "tight 80 seg 0");
    approx(state.segment_width_at(1), 24.0, 1e-4, "tight 80 seg 1");
    approx(state.segment_width_at(2), 36.0, 1e-4, "tight 80 seg 2");

    // Tight 1000 dp: allowed = 992; scale = 992 / 240 (upscale).
    state.width = 1000.0;
    let upscale = 992.0 / 240.0;
    approx(
        state.segment_width_at(2),
        120.0 * upscale,
        1e-4,
        "tight 1000 seg 2",
    );
}

#[test]
fn sliding_width_sync_writes_clamped_widths_as_flex_basis() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "BBB"), (30, "CC")], Some(10))
            .proportional_width(true)
            .width(176.0)
            .spawn(commands, parent, theme)
    });
    fake_root_layout(&mut app, control, 352.0, 32.0);
    app.update();

    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .clone();
    approx(state.width, 352.0, 1e-4, "adopted width");
    let total: f32 = state.label_widths.iter().sum();
    let available = 2.0f32.mul_add(-1.0, 2.0f32.mul_add(-3.0, 352.0));
    let scale = available / total;
    for (index, value) in [10_u32, 20, 30].into_iter().enumerate() {
        let expected = state.label_widths[index] * scale;
        approx(
            state.segment_width_at(index),
            expected,
            1e-4,
            "clamped segment width",
        );
        let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(value));
        let segment_node = node(&app, segment);
        assert_eq!(segment_node.flex_grow, 0.0);
        let Val::Px(basis) = segment_node.flex_basis else {
            panic!("sliding segment {value} basis must be px");
        };
        approx(basis, expected, 1e-3, "layout basis matches geometry");
    }
}

// ── CUP-19: auto height + text-scale line height ─────────────────────

#[test]
fn sliding_height_auto_grows_and_line_height_follows_text_scale() {
    let mut app = selection_test_app();
    let control = sliding_three_item(&mut app);
    assert_eq!(node(&app, control).height, Val::Auto);
    assert_eq!(node(&app, control).min_height, Val::Px(32.0));
    let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(10));
    assert_eq!(
        app.world().entity(segment).get::<LineHeight>(),
        Some(&LineHeight::Px(28.0))
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.5;
    app.update();
    // 13 dp × 2.5 = 32.5 dp > the 28 dp floor: the line box grows with
    // the scaled label instead of clipping (CUP-19).
    let font = app
        .world()
        .entity(segment)
        .get::<TextFont>()
        .expect("segment font");
    assert_eq!(
        font.font_size,
        FontSize::Px(SLIDING_SEGMENTED_FONT_DP * 2.5)
    );
    assert_eq!(
        app.world().entity(segment).get::<LineHeight>(),
        Some(&LineHeight::Px(SLIDING_SEGMENTED_FONT_DP * 2.5))
    );

    // The laid-out auto height feeds the thumb/separator geometry: at a
    // resolved 43 dp height the thumb is 39 dp tall and the separator
    // spans 43 - 14 = 29 dp starting at top 7.
    fake_root_layout(&mut app, control, 176.0, 43.0);
    app.update();
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    approx(state.laid_out_height, 43.0, 1e-4, "adopted height");
    let thumb = child_with(&app, control, CupertinoControlPart::SlidingThumb);
    assert_eq!(node(&app, thumb).height, Val::Px(39.0));
    let separator = child_with(&app, control, CupertinoControlPart::SlidingSeparator);
    let separator_node = node(&app, separator);
    assert_eq!(separator_node.top, Val::Px(7.0));
    assert_eq!(separator_node.height, Val::Px(29.0));
}

// ── CUP-61: velocity reset + TweenSequence momentary pulse ───────────

#[test]
fn sliding_retarget_resets_spring_velocity_without_jumping() {
    let mut app = selection_test_app();
    let control = sliding_three_item(&mut app);
    let mut state = app
        .world_mut()
        .get_mut::<CupertinoSlidingSegmentedControlState>(control)
        .expect("sliding state");
    assert!(state.select_index(2));
    assert!(state.advance(0.05, false));
    assert!(
        state.thumb_spring.left.velocity > 0.0,
        "spring moving towards segment 2"
    );
    let before_left = state.thumb_spring.left_value();
    let before_width = state.thumb_spring.width_value();

    assert!(state.select_index(0));
    assert_eq!(state.thumb_spring.left_value(), before_left);
    assert_eq!(state.thumb_spring.width_value(), before_width);
    assert_eq!(
        state.thumb_spring.left.velocity, 0.0,
        "Flutter restarts the spring simulation at rest"
    );
    assert_eq!(state.thumb_spring.width.velocity, 0.0);
}

#[test]
fn sliding_momentary_pulse_matches_tween_sequence_peak_and_returns() {
    // Flutter TweenSequence weights 50/50: current -> 1.05 -> 1.0 over
    // the spring-driven controller progress.
    approx(sliding_segment_momentary_pulse(1.0, 0.0), 1.0, 1e-6, "t=0");
    approx(
        sliding_segment_momentary_pulse(1.0, 0.25),
        1.025,
        1e-6,
        "t=0.25",
    );
    approx(
        sliding_segment_momentary_pulse(1.0, 0.5),
        1.05,
        1e-6,
        "peak at t=0.5",
    );
    approx(
        sliding_segment_momentary_pulse(1.0, 0.75),
        1.025,
        1e-6,
        "t=0.75",
    );
    approx(sliding_segment_momentary_pulse(1.0, 1.0), 1.0, 1e-6, "t=1");

    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B"), (30, "C")], Some(10))
            .is_momentary(true)
            .width(176.0)
            .spawn(commands, parent, theme)
    });
    press(&mut app, control, 8.0);
    let mut max_scale = 1.0_f32;
    let mut saw_active = false;
    for _ in 0..220 {
        tick(&mut app, Duration::from_millis(8));
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state");
        let pulse = state.content_pulses[0];
        if pulse.active {
            saw_active = true;
            let expected = sliding_segment_momentary_pulse(pulse.start_scale, pulse.progress.value);
            approx(
                state.content_scale_at(0),
                expected,
                1e-4,
                "pulse sequence evaluation",
            );
        }
        let scale = state.content_scale_at(0);
        assert!(
            scale <= 1.05 + 1e-4,
            "pulse never exceeds the peak: {scale}"
        );
        max_scale = max_scale.max(scale);
    }
    assert!(saw_active, "the momentary press started a pulse");
    approx(max_scale, 1.05, 0.005, "pulse reaches the 1.05 peak");
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert!(state.pressed, "still held after the pulse settled");
    approx(
        state.content_scale_at(0),
        1.0,
        0.005,
        "pulse returns to 1.0 while pressed",
    );
    release_at(&mut app, control, 8.0);
    tick(&mut app, Duration::from_millis(500));
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    approx(
        state.content_scale_at(0),
        1.0,
        1e-3,
        "released pulse at rest",
    );
}

// ── CUP-62: full 412 ms separator duration ───────────────────────────

#[test]
fn sliding_separator_retarget_runs_full_412ms_duration() {
    let mut app = selection_test_app();
    let control = sliding_three_item(&mut app);
    let mut state = app
        .world_mut()
        .get_mut::<CupertinoSlidingSegmentedControlState>(control)
        .expect("sliding state");
    assert!(state.select_index(1));
    assert!(state.advance(0.100, false));
    let mid = state.separator_opacity_at(1);
    assert!(mid > 0.5 && mid < 1.0, "mid fade: {mid}");

    // Retarget mid-fade back to visible: Flutter's explicit-duration
    // `animateTo` ignores the remaining fraction and runs the full
    // 412 ms from the current opacity (CUP-62).
    assert!(state.select_index(0));
    let _ = state.advance(0.0, false);
    let tween = state.separator_opacities[1];
    approx(
        tween.duration_secs,
        SLIDING_SEGMENTED_ANIMATION_SECS,
        1e-6,
        "full 412 ms duration",
    );
    approx(tween.from, mid, 1e-4, "retarget starts from current value");
    let _ = state.advance(0.206, false);
    let expected = EasingCurve::Ease.ease(0.5).mul_add(1.0 - mid, mid);
    approx(
        state.separator_opacity_at(1),
        expected,
        1e-3,
        "half-duration eased value",
    );
    let _ = state.advance(0.206, false);
    approx(
        state.separator_opacity_at(1),
        1.0,
        1e-4,
        "settles after the full 412 ms",
    );
}
