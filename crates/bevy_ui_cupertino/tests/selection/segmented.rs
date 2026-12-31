//! Segmented tests, split from `selection`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.
#![allow(clippy::suboptimal_flops)]
#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use accesskit::{Role, Toggled};
use bevy::app::App;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{FocusedInput, InputFocus};
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, UiGlobalTransform, UiRect, UiScale, UiTransform, Val};
use bevy_a11y::AccessibilityNode;

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSegmentedChanged, CupertinoSegmentedControl,
    CupertinoSegmentedControlState, CupertinoSlidingSegmentedControl,
    CupertinoSlidingSegmentedControlState, SEGMENTED_CONTROL_PADDING_DP,
    SLIDING_SEGMENTED_DEFAULT_WIDTH_DP,
};
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::{CupertinoTextDirection, CupertinoThemeData};
use bevy_ui_cupertino::foundations::{CupertinoBgColor, CupertinoTextColor};

use super::common::{node, selection_test_app, spawn_widget, tick};
use super::{activate, child_with, collect, collected, drag_at, press, release_at};

// ── CupertinoSegmentedControl ───────────────────────────────────────

/// Builds a three-item classic segmented control.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the split segmented test modules"
)]
pub(crate) fn classic_control() -> CupertinoSegmentedControl {
    CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
}

#[test]
fn classic_segmented_insets_and_equalizes_segments() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });

    // Flutter pads the control by 16 dp on each side, so it does not span the
    // full parent width (`_kHorizontalItemPadding`,
    // `segmented_control.dart:19`, applied around the whole control at
    // `segmented_control.dart:544-547`).
    assert_eq!(SEGMENTED_CONTROL_PADDING_DP, 16.0);
    assert_eq!(
        node(&app, control).margin,
        UiRect::horizontal(Val::Px(SEGMENTED_CONTROL_PADDING_DP))
    );

    // Every segment carries `flex_grow: 0` and the widest label's
    // intrinsic width as its shared flex basis (CUP-16; Flutter sizes
    // every segment to exactly the widest child's intrinsic width,
    // `segmented_control.dart:751-767`, so the control shrink-wraps
    // instead of stretching into a loose parent. Segments carry no
    // padding of their own (CUP-07): the 16 dp outer padding stays
    // on the control.
    let font_size = app
        .world()
        .resource::<CupertinoThemeData>()
        .text_theme
        .text
        .font_size;
    let widest_intrinsic = 5.0 * font_size * 0.55;
    for value in 0..3 {
        let segment = child_with(&app, control, CupertinoControlPart::Segment(value));
        assert_eq!(
            node(&app, segment).flex_basis,
            Val::Px(widest_intrinsic),
            "segment {value} uses the widest label intrinsic as basis"
        );
        assert_eq!(node(&app, segment).flex_grow, 0.0);
        assert_eq!(
            node(&app, segment).padding,
            UiRect::default(),
            "segment {value} must not carry its own horizontal padding"
        );
    }
}

#[test]
fn classic_segmented_tap_selects_and_emits() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);

    let segment = child_with(&app, control, CupertinoControlPart::Segment(2));
    activate(&mut app, segment);

    {
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSegmentedControlState>()
            .expect("segmented state");
        assert_eq!(state.selected_index, Some(2));
        assert_eq!(state.selected_value(), Some(2));
    }
    assert_eq!(
        collected(&events),
        vec![CupertinoSegmentedChanged {
            entity: control,
            value: 2,
        }]
    );

    // Reselecting the active segment is a no-op.
    activate(&mut app, segment);
    assert_eq!(collected(&events).len(), 1);
}

#[test]
fn classic_segmented_colours_follow_runtime_primary_change() {
    // Regression: spawn-derived selected/border colours copied the
    // primary value, so a runtime `primary_color` change never
    // reached the control.
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    app.update();
    let selected = child_with(&app, control, CupertinoControlPart::Segment(0));
    assert_eq!(
        app.world()
            .entity(selected)
            .get::<CupertinoBgColor>()
            .expect("selected segment binding")
            .0,
        CupertinoThemeData::default().primary_color
    );

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .primary_color = CupertinoColors::SYSTEM_RED;
    app.update();

    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSegmentedControlState>()
        .expect("segmented state");
    assert_eq!(state.selected_color, CupertinoColors::SYSTEM_RED);
    assert_eq!(state.border_color, CupertinoColors::SYSTEM_RED);
    assert_eq!(
        app.world()
            .entity(selected)
            .get::<CupertinoBgColor>()
            .expect("selected segment binding")
            .0,
        CupertinoColors::SYSTEM_RED,
        "selected segment fill follows the runtime primary"
    );
}

#[test]
fn classic_segmented_press_shows_feedback() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    let segment = child_with(&app, control, CupertinoControlPart::Segment(1));

    press(&mut app, segment, 8.0);

    let fill = app
        .world()
        .entity(segment)
        .get::<CupertinoBgColor>()
        .expect("segment background binding")
        .0;
    // The pressed overlay is the primary colour at 20 % opacity,
    // re-solved against the white scaffold so Bevy's linear blend
    // lands on Flutter's sRGB blend (204, 228, 255) over the page.
    assert!(fill.color.alpha() < 1.0);
    let expected = bevy_ui_cupertino::foundation::srgb_exact_color(
        Color::srgb_u8(0, 122, 255),
        Color::WHITE,
        0.2,
    );
    let (actual_lin, expected_lin) = (fill.color.to_linear(), expected.to_linear());
    assert!(
        (fill.color.alpha() - expected.alpha()).abs() < 1e-4
            && (actual_lin.red - expected_lin.red).abs() < 1e-3
            && (actual_lin.green - expected_lin.green).abs() < 1e-3
            && (actual_lin.blue - expected_lin.blue).abs() < 1e-3,
        "pressed fill {fill:?} vs exact solve {expected:?}"
    );
}

#[test]
fn classic_segmented_colours_fade_over_165ms() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    let segment2 = child_with(&app, control, CupertinoControlPart::Segment(2));

    activate(&mut app, segment2);
    // Frozen clock: `activate`'s bare update advances nothing, so exactly
    // 82 ms into the 165 ms linear fade the newly selected segment is
    // halfway from the pressed colour (20 % primary) to active blue:
    // Flutter's forward tween starts at the pressed colour
    // (`segmented_control.dart:343,386-391`).
    tick(&mut app, Duration::from_millis(82));
    let fill = app
        .world()
        .entity(segment2)
        .get::<CupertinoBgColor>()
        .expect("segment background binding")
        .0
        .color
        .to_srgba();
    let t = 82.0 / 165.0;
    let blue = Color::srgb_u8(0, 122, 255);
    let nominal_alpha = 0.2 + t * 0.8;
    let expected =
        bevy_ui_cupertino::foundation::srgb_exact_color(blue, Color::WHITE, nominal_alpha);
    let (actual_lin, expected_lin) = (Color::Srgba(fill).to_linear(), expected.to_linear());
    assert!(
        (fill.alpha - expected.alpha()).abs() < 1e-3 && fill.alpha > 0.5 && fill.alpha < 1.0,
        "mid-fade alpha at 82 ms: {fill:?}, expected solved {}",
        expected.alpha()
    );
    assert!(
        (actual_lin.red - expected_lin.red).abs() < 1e-3
            && (actual_lin.green - expected_lin.green).abs() < 1e-3
            && (actual_lin.blue - expected_lin.blue).abs() < 1e-3,
        "mid-fade colour at 82 ms: {fill:?} vs exact solve {expected:?}"
    );

    tick(&mut app, Duration::from_millis(83));
    let settled = app
        .world()
        .entity(segment2)
        .get::<CupertinoBgColor>()
        .expect("segment background binding")
        .0
        .color
        .to_srgba();
    let blue = CupertinoColors::ACTIVE_BLUE.color.to_srgba();
    assert!((settled.red - blue.red).abs() < 1e-3, "{settled:?}");
    assert!((settled.green - blue.green).abs() < 1e-3, "{settled:?}");
}

#[test]
fn classic_segmented_disabled_emits_nothing() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control()
            .disabled_segment(1)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);

    let segment = child_with(&app, control, CupertinoControlPart::Segment(1));
    activate(&mut app, segment);

    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSegmentedControlState>()
        .expect("segmented state");
    assert_eq!(state.selected_index, Some(0));
    assert_eq!(collected(&events), [] as [CupertinoSegmentedChanged; 0]);
}

// ── CupertinoSlidingSegmentedControl ────────────────────────────────

/// Builds a three-item sliding segmented control.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared between the split segmented test modules"
)]
pub(crate) fn sliding_control() -> CupertinoSlidingSegmentedControl {
    CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B"), (30, "C")], Some(10)).width(176.0)
}

#[test]
fn sliding_segmented_fills_the_parent_by_default() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B")], Some(10))
            .spawn(commands, parent, theme)
    });
    // Intrinsic auto width (WP-2): equal flex_grow segments size the row.
    assert_eq!(node(&app, control).width, Val::Auto);
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    // Headless: no layout resolves the parent width, so the fallback is kept.
    assert_eq!(state.width, SLIDING_SEGMENTED_DEFAULT_WIDTH_DP);
}

#[test]
fn sliding_segmented_thumb_targets_follow_the_selection() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });

    {
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state");
        // (176 - 2 * 3 padding - 2 * 1 separator) / 3 segments = 56 dp each.
        assert!((state.segment_width() - 168.0 / 3.0).abs() < 1e-4);
        assert!((state.thumb_target_for(0) - 2.0).abs() < 1e-4);
        assert!((state.thumb_target_for(2) - 2.0f32.mul_add(57.0, 2.0)).abs() < 1e-4);
        assert!((state.thumb_width() - (168.0 / 3.0 + 2.0)).abs() < 1e-4);
    }

    let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(30));
    activate(&mut app, segment);

    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .clone();
    assert_eq!(state.selected_index, Some(2));
    assert_eq!(state.selected_value(), Some(30));
    let target = 2.0f32.mul_add(57.0, 2.0);
    assert!((state.thumb_spring.left.target - target).abs() < 1e-4);
    assert!((state.thumb_spring.width.target - state.thumb_width()).abs() < 1e-4);

    // The critically damped spring (stiffness 503.551, damping 44.8799)
    // is past halfway at 100 ms: the exact analytic fraction is
    // ≈ 0.656 of the travel (mid ≈ 76.35), where the former
    // semi-implicit Euler at 10 ms substeps landed at ≈ 0.69
    // (mid ≈ 80.6). Strictly between the two segment stops, and settles
    // exactly on the target.
    let mut spring = state.thumb_spring;
    let _ = spring.step(0.1, false);
    let mid = spring.left_value();
    assert!(
        mid > f32::mul_add(target - 2.0, 0.55, 2.0),
        "spring at 100 ms: {mid}"
    );
    assert!(mid < target, "spring at 100 ms: {mid}");
    assert!((mid - 76.35).abs() < 1.0, "spring at 100 ms: {mid}");
    let _ = spring.step(1.0, false);
    assert!((spring.left_value() - target).abs() < 1e-3);
    assert!(spring.is_settled());
}

#[test]
fn sliding_segmented_labels_follow_the_selection() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let label_color = |app: &App, value: u32| {
        let segment = child_with(app, control, CupertinoControlPart::SlidingSegment(value));
        app.world()
            .entity(segment)
            .get::<CupertinoTextColor>()
            .expect("label colour binding")
            .0
    };

    // WP-10/C22 (Flutter `sliding_segmented_control.dart:205-214`):
    // enabled segments all inherit the theme text colour — emphasis
    // is the w500→w600 font-weight step, not a secondary-label tint.
    // (Representation differs — theme label is linear-encoded — so
    // compare the resolved sRGB values.)
    let label_srgba = CupertinoColors::LABEL.color.to_srgba();
    let label_weight = |app: &App, value: u32| {
        let segment = child_with(app, control, CupertinoControlPart::SlidingSegment(value));
        app.world()
            .entity(segment)
            .get::<bevy::text::TextFont>()
            .expect("label font")
            .weight
            .0
    };
    for value in [10, 20, 30] {
        assert_eq!(
            label_color(&app, value).color.to_srgba(),
            label_srgba,
            "enabled segment {value} inherits the theme text colour"
        );
    }
    // Initially segment 10 is emphasised by weight only.
    assert_eq!(label_weight(&app, 10), 600);
    assert_eq!(label_weight(&app, 20), 500);
    assert_eq!(label_weight(&app, 30), 500);

    let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    activate(&mut app, segment);

    // The emphasis lerps to the new selection over 200 ms (Flutter's
    // `AnimatedDefaultTextStyle`): at zero elapsed time the weights
    // have not moved yet…
    assert_eq!(label_weight(&app, 10), 600);
    assert_eq!(label_weight(&app, 20), 500);
    assert_eq!(label_weight(&app, 30), 500);
    // …and settle on the new selection after the lerp.
    tick(&mut app, Duration::from_millis(250));
    assert_eq!(label_weight(&app, 10), 500);
    assert_eq!(label_weight(&app, 20), 600);
    assert_eq!(label_weight(&app, 30), 500);
}

#[test]
fn sliding_thumb_press_scale_shrinks_towards_095() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let thumb = child_with(&app, control, CupertinoControlPart::SlidingThumb);

    press(&mut app, control, 8.0);
    // Step in frame-sized increments (16 ms), like a real display.
    for _ in 0..12 {
        tick(&mut app, Duration::from_millis(16));
    }
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert!(state.pressed);
    assert_eq!(state.thumb_scale.target, 0.95);
    assert!(
        state.thumb_scale.value < 1.0 && state.thumb_scale.value > 0.95,
        "press scale mid-spring: {}",
        state.thumb_scale.value
    );
    // WP-10: the press scale is thumb *geometry* (Flutter scales the
    // thumb rect, anchored at the highlighted segment's edge —
    // segment 10 is leftmost, so its left edge stays pinned at the
    // thumb target while width/height shrink towards 0.95).
    let thumb_node = node(&app, thumb);
    let base_width = state.thumb_width();
    let base_height = 28.0;
    let scaled_width = base_width * state.thumb_scale.value;
    let Val::Px(width) = thumb_node.width else {
        panic!("thumb width should be px");
    };
    let Val::Px(left) = thumb_node.left else {
        panic!("thumb left should be px");
    };
    let Val::Px(height) = thumb_node.height else {
        panic!("thumb height should be px");
    };
    assert!(
        (width - scaled_width).abs() < 1e-4,
        "scaled thumb width {width} vs {scaled_width}"
    );
    assert!(
        (left - state.thumb_target_for(0)).abs() < 1e-4,
        "leftmost thumb stays left-anchored: {left}"
    );
    assert!(
        f32::mul_add(base_height, -state.thumb_scale.value, height).abs() < 1e-4,
        "scaled thumb height {height}"
    );
    let transform = app
        .world()
        .entity(thumb)
        .get::<UiTransform>()
        .expect("thumb transform");
    assert_eq!(transform.scale, Vec2::ONE);

    release_at(&mut app, control, 8.0);
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert!(!state.pressed);
    assert_eq!(state.thumb_scale.target, 1.0);
}

#[test]
fn sliding_resize_retargets_spring_without_snapping() {
    let mut state = app_sliding_state_at_third_segment();
    // Slide a little so the spring is mid-flight with velocity.
    let _ = state.thumb_spring.step(0.05, false);
    let before = state.thumb_spring.left_value();
    let velocity = state.thumb_spring.left.velocity;
    assert!(velocity > 0.0, "spring should be moving: {velocity}");

    state.width = 352.0;
    state.retarget_thumb();

    // CUP-61: the current rect is preserved (no jump) and the velocity
    // resets to zero, mirroring Flutter's fresh spring simulation on
    // `animateWith` ("Every time a new spring animation starts the
    // previous animation stops").
    assert_eq!(state.thumb_spring.left_value(), before);
    assert_eq!(state.thumb_spring.left.velocity, 0.0);
    assert_eq!(state.thumb_spring.width.velocity, 0.0);
    let expected_target = 2.0f32.mul_add((352.0 - 6.0 - 2.0) / 3.0 + 1.0, 2.0);
    assert!((state.thumb_spring.left.target - expected_target).abs() < 1e-3);
    assert!(state.thumb_spring.left.target > before);
}

/// Builds a sliding state parked on the third segment by cloning the
/// component of a freshly spawned control.
fn app_sliding_state_at_third_segment() -> CupertinoSlidingSegmentedControlState {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let mut state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .clone();
    assert!(state.select_index(2));
    state
}

#[test]
fn sliding_segmented_tap_emits_changed() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);

    let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    activate(&mut app, segment);

    assert_eq!(
        collected(&events),
        vec![CupertinoSegmentedChanged {
            entity: control,
            value: 20,
        }]
    );
}

#[test]
fn sliding_segmented_drag_commits_only_on_release() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);
    let thumb = child_with(&app, control, CupertinoControlPart::SlidingThumb);

    // Flutter drag model: the press lands on the selected segment
    // (thumb drag), then the drag moves the *highlight* — the thumb
    // springs toward the highlighted rect instead of following the
    // pointer (headless: pointer x is treated as local; 120 is in
    // segment 2).
    press(&mut app, control, 8.0);
    drag_at(&mut app, control, 120.0, 120.0);
    {
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state");
        assert!(state.dragging);
        assert!(state.is_thumb_dragging());
        assert_eq!(
            state.selected_index,
            Some(0),
            "not committed during the drag"
        );
        assert_eq!(state.highlighted_index(), Some(2));
        // Spring target is the segment rect, not the pointer position.
        assert!((state.thumb_spring.left.target - state.thumb_target_for(2)).abs() < 1e-4);
    }
    assert!(
        collected(&events).is_empty(),
        "no change event before release"
    );
    let _ = thumb;
    // The highlighted label is heading for the drag target: the
    // inherited theme text colour (linear-encoded in the theme),
    // with the weight lerping toward w600 over 200 ms (at zero
    // elapsed time it still reads w500; see the settle below).
    let seg30 = child_with(&app, control, CupertinoControlPart::SlidingSegment(30));
    assert_eq!(
        app.world()
            .entity(seg30)
            .get::<CupertinoTextColor>()
            .expect("label colour")
            .0
            .color
            .to_srgba(),
        CupertinoColors::LABEL.color.to_srgba()
    );
    assert_eq!(
        app.world()
            .entity(seg30)
            .get::<bevy::text::TextFont>()
            .expect("label font")
            .weight
            .0,
        500,
        "weight lerp has not advanced at zero elapsed time"
    );
    tick(&mut app, Duration::from_millis(250));
    assert_eq!(
        app.world()
            .entity(seg30)
            .get::<bevy::text::TextFont>()
            .expect("label font")
            .weight
            .0,
        600,
        "highlight weight settles at w600 after the lerp"
    );

    release_at(&mut app, control, 120.0);
    assert_eq!(
        collected(&events),
        vec![CupertinoSegmentedChanged {
            entity: control,
            value: 30,
        }]
    );
    {
        let state = app
            .world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state");
        assert!(!state.dragging);
        assert_eq!(state.selected_index, Some(2));
    }

    // Dragging back commits on release too.
    drag_at(&mut app, control, 30.0, -90.0);
    assert_eq!(collected(&events).len(), 1, "still uncommitted mid-drag");
    release_at(&mut app, control, 30.0);
    assert_eq!(
        collected(&events).last(),
        Some(&CupertinoSegmentedChanged {
            entity: control,
            value: 10,
        })
    );
}

#[test]
fn sliding_segmented_drag_commits_on_release_over_other_segment() {
    // Real picking shape with Bevy's `RadioGroupPlugin` live: segments
    // carry `RadioButton`, whose press/release observers call
    // `propagate(false)`, so a press on one segment and a release over
    // another never bubble to the root observers. The segment-level
    // release observer must still commit the segment under the release
    // point. `RadioGroupPlugin` is registered (guarded) by
    // `CupertinoSelectionPlugin`, so it must not be added again here.
    use bevy::prelude::{MinimalPlugins, Time};
    use bevy::time::{TimeUpdateStrategy, Virtual};

    use bevy_ui_cupertino::components::selection::CupertinoSelectionPlugin;
    use bevy_ui_cupertino::foundations::CupertinoFoundationsPlugin;

    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        CupertinoFoundationsPlugin,
        CupertinoSelectionPlugin,
    ));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();

    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);
    let home = child_with(&app, control, CupertinoControlPart::SlidingSegment(10));
    let plan = child_with(&app, control, CupertinoControlPart::SlidingSegment(30));

    press(&mut app, home, 30.0);
    drag_at(&mut app, home, 120.0, 90.0);
    assert_eq!(
        app.world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state")
            .selected_index,
        Some(0),
        "not committed during the drag"
    );
    assert!(collected(&events).is_empty(), "no event before release");

    release_at(&mut app, plan, 120.0);
    assert_eq!(
        collected(&events),
        vec![CupertinoSegmentedChanged {
            entity: control,
            value: 30,
        }],
        "release over the third segment commits it"
    );
    assert_eq!(
        app.world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state")
            .selected_index,
        Some(2)
    );
}

#[test]
fn sliding_segmented_disabled_emits_nothing() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().disabled().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);

    let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    activate(&mut app, segment);
    drag_at(&mut app, control, 120.0, 120.0);

    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert_eq!(state.selected_index, Some(0));
    assert_eq!(collected(&events), [] as [CupertinoSegmentedChanged; 0]);
}

#[test]
fn classic_null_selection_selects_nothing_until_activated() {
    // Flutter null `groupValue`: no segment appears selected
    // (`segmented_control.dart:94-100`).
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0, "One"), (1, "Two")], None)
            .spawn(commands, parent, theme)
    });
    app.update();
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSegmentedControlState>()
        .expect("segmented state");
    assert_eq!(state.selected_index, None);
    assert_eq!(state.selected_value(), None);
    for value in [0_u32, 1] {
        let segment = child_with(&app, control, CupertinoControlPart::Segment(value));
        let node = app
            .world()
            .entity(segment)
            .get::<AccessibilityNode>()
            .expect("segment a11y");
        assert_eq!(node.is_selected(), Some(false));
        assert_eq!(node.toggled(), Some(Toggled::False));
        let fill = app
            .world()
            .entity(segment)
            .get::<CupertinoBgColor>()
            .expect("segment bg")
            .0
            .color
            .to_srgba();
        assert!(
            fill.red > 0.99 && fill.alpha > 0.99,
            "unselected (white) fill with no selection: {fill:?}"
        );
    }

    let two = child_with(&app, control, CupertinoControlPart::Segment(1));
    activate(&mut app, two);
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSegmentedControlState>()
        .expect("segmented state");
    assert_eq!(state.selected_index, Some(1));
}

#[test]
fn sliding_null_selection_paints_no_thumb() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B")], None)
            .width(176.0)
            .spawn(commands, parent, theme)
    });
    app.update();
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert_eq!(state.selected_index, None);
    assert_eq!(state.highlighted_index(), None);
    let thumb = child_with(&app, control, CupertinoControlPart::SlidingThumb);
    assert_eq!(
        node(&app, thumb).width,
        Val::Px(0.0),
        "no thumb without selection"
    );

    let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    activate(&mut app, segment);
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert_eq!(state.selected_index, Some(1));
}

#[test]
fn classic_arrow_key_roves_focus_and_selection() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    let first = child_with(&app, control, CupertinoControlPart::Segment(0));
    let second = child_with(&app, control, CupertinoControlPart::Segment(1));
    app.update();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(first, bevy::input_focus::FocusCause::Navigated);

    let key = KeyboardInput {
        key_code: KeyCode::ArrowRight,
        logical_key: Key::Unidentified(NativeKey::Unidentified),
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    };
    app.world_mut()
        .trigger(FocusedInput::new(first, key, Entity::PLACEHOLDER));
    app.update();
    app.update();

    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSegmentedControlState>()
        .expect("segmented state");
    assert_eq!(
        state.selected_index,
        Some(1),
        "selection roved with the arrow"
    );
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(second),
        "focus roved with the arrow"
    );
    // Roving tab index: the selected segment is the single tab stop.
    assert_eq!(
        app.world().entity(second).get::<TabIndex>(),
        Some(&TabIndex(0))
    );
    assert_eq!(
        app.world().entity(first).get::<TabIndex>(),
        Some(&TabIndex(-1))
    );
}

#[test]
fn segmented_rtl_arrows_follow_radio_group_reading_order() {
    // #375: Flutter's `RadioGroup` shortcuts are unconditional
    // (`radio_group.dart:97-100`): Right selects next in reading
    // order. On the mirrored RTL row that advances physically left.
    let key_on = |app: &mut App, entity: Entity, key_code: KeyCode| {
        app.world_mut().trigger(FocusedInput::new(
            entity,
            KeyboardInput {
                key_code,
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            },
            Entity::PLACEHOLDER,
        ));
        app.update();
        app.update();
    };
    let rtl_app = |app: &mut App| {
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .direction = CupertinoTextDirection::Rtl;
    };
    let classic_sel = |app: &App, control: Entity| {
        app.world()
            .entity(control)
            .get::<CupertinoSegmentedControlState>()
            .expect("segmented state")
            .selected_index
    };
    let sliding_sel = |app: &App, control: Entity| {
        app.world()
            .entity(control)
            .get::<CupertinoSlidingSegmentedControlState>()
            .expect("sliding state")
            .selected_index
    };
    let mut app = selection_test_app();
    rtl_app(&mut app);
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    app.update();
    let first = child_with(&app, control, CupertinoControlPart::Segment(0));
    let second = child_with(&app, control, CupertinoControlPart::Segment(1));
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(first, bevy::input_focus::FocusCause::Navigated);
    key_on(&mut app, first, KeyCode::ArrowRight);
    assert_eq!(
        classic_sel(&app, control),
        Some(1),
        "RTL classic ArrowRight selects next"
    );
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(second));
    key_on(&mut app, second, KeyCode::ArrowLeft);
    assert_eq!(
        classic_sel(&app, control),
        Some(0),
        "RTL classic ArrowLeft selects previous"
    );
    let mut app = selection_test_app();
    rtl_app(&mut app);
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    app.update();
    let first = child_with(&app, control, CupertinoControlPart::SlidingSegment(10));
    let second = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(first, bevy::input_focus::FocusCause::Navigated);
    key_on(&mut app, first, KeyCode::ArrowRight);
    assert_eq!(
        sliding_sel(&app, control),
        Some(1),
        "RTL sliding ArrowRight selects next"
    );
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(second));
    key_on(&mut app, second, KeyCode::ArrowLeft);
    assert_eq!(
        sliding_sel(&app, control),
        Some(0),
        "RTL sliding ArrowLeft selects previous"
    );
}

#[test]
fn classic_newly_selected_fade_starts_at_pressed_colour() {
    // Flutter's forward tween begins at the pressed colour
    // (`segmented_control.dart:343,386-391`): the newly selected
    // segment fades pressed -> selected, not unselected -> selected.
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    let segment2 = child_with(&app, control, CupertinoControlPart::Segment(2));
    activate(&mut app, segment2);

    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSegmentedControlState>()
        .expect("segmented state");
    assert_eq!(
        state.segment_fades[2].from_background, state.pressed_color,
        "newly selected segment fades from the pressed colour"
    );
    assert_eq!(
        state.segment_fades[0].from_background, state.selected_color,
        "deselecting segment fades from the selected colour"
    );
}

#[test]
fn sliding_disabled_child_is_skipped_by_drag() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control()
            .disabled_child(20)
            .spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);
    app.update();

    // Press on the selected segment, drag onto the disabled middle
    // segment: the highlight never moves there and release commits
    // nothing new.
    press(&mut app, control, 8.0);
    drag_at(&mut app, control, 60.0, 52.0);
    release_at(&mut app, control, 60.0);
    app.update();
    assert!(
        collected(&events).is_empty(),
        "disabled segment never commits"
    );
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert_eq!(state.selected_index, Some(0));
    // The disabled label paints the disabled content colour,
    // re-solved against the white scaffold at its nominal alpha.
    let middle = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    // The disabled label sits on the track, so it solves against
    // the opaque track composite over the scaffold, not the scaffold.
    let track_fill = CupertinoColors::TERTIARY_SYSTEM_FILL.color;
    let backdrop = bevy_ui_cupertino::foundation::srgb_blended_color(
        track_fill,
        Color::WHITE,
        track_fill.alpha(),
    );
    let disabled_alpha = bevy_ui_cupertino::foundation::srgb_exact_color(
        Color::srgba_u8(122, 122, 122, 115),
        backdrop,
        115.0 / 255.0,
    )
    .alpha();
    let painted = app
        .world()
        .entity(middle)
        .get::<CupertinoTextColor>()
        .expect("label colour")
        .0
        .color;
    assert!(
        (painted.alpha() - disabled_alpha).abs() < 1e-4,
        "disabled label alpha {painted:?} vs solved {disabled_alpha}"
    );
}

#[test]
fn segment_nodes_carry_their_item_labels() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        classic_control().spawn(commands, parent, theme)
    });
    app.update();

    let two = child_with(&app, control, CupertinoControlPart::Segment(1));
    let node = app
        .world()
        .get::<AccessibilityNode>(two)
        .expect("segment accessibility node");
    assert_eq!(node.role(), Role::RadioButton);
    assert_eq!(node.label(), Some("Two"));
    assert_eq!(node.is_selected(), Some(false));

    // Selecting the segment keeps the label and flips selected.
    activate(&mut app, two);
    let node = app
        .world()
        .get::<AccessibilityNode>(two)
        .expect("segment accessibility node");
    assert_eq!(node.label(), Some("Two"));
    assert_eq!(node.is_selected(), Some(true));
}

#[test]
fn sliding_segmented_tap_with_ui_scale() {
    let mut app = selection_test_app();
    app.world_mut().insert_resource(UiScale(2.0));
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        sliding_control().spawn(commands, parent, theme)
    });
    let events = collect::<CupertinoSegmentedChanged>(&mut app, control);
    // Stamp the 176x28 dp control as a UiScale(2.0) layout pass leaves
    // it: physical size and centre times two, factor halved.
    app.world_mut().entity_mut(control).insert((
        ComputedNode {
            size: Vec2::new(352.0, 56.0),
            inverse_scale_factor: 0.5,
            ..ComputedNode::default()
        },
        UiGlobalTransform::from_xy(176.0, 28.0),
    ));

    // The middle segment centres at 88 dp, i.e. 176 window px.
    press(&mut app, control, 176.0);
    release_at(&mut app, control, 176.0);
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert_eq!(state.selected_value(), Some(20));
    assert_eq!(
        collected(&events),
        vec![CupertinoSegmentedChanged {
            entity: control,
            value: 20
        }]
    );
}
