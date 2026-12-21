//! Wave 29 / WP-29-1 segmented-quality tests: CUP-16/17 tight-parent
//! layout widths without an authored width and `TextScale` intrinsic
//! bases, plus CUP-61 continuous same-segment drags preserving the
//! thumb spring velocity.
#![allow(clippy::suboptimal_flops)]
#![allow(clippy::module_name_repetitions)]

use bevy::app::App;
use bevy::math::Vec2;
use bevy::text::{FontSize, TextFont, TextLayoutInfo};
use bevy::ui::{AlignItems, ComputedNode, FlexDirection, Node, Val};

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSegmentedControl, CupertinoSlidingSegmentedControl,
    CupertinoSlidingSegmentedControlState,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{computed_size, node, selection_test_app, spawn_widget, test_app_with_ui};
use super::{child_with, drag_at};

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

// ── CUP-16/17: TextScale intrinsic bases ──────────────────────────────

#[test]
fn classic_text_scale_updates_intrinsic_flex_basis() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
            .spawn(commands, parent, theme)
    });
    let base_font_size = app
        .world()
        .resource::<CupertinoThemeData>()
        .text_theme
        .text
        .font_size;
    // Flutter `_calculateChildSize`: widest intrinsic label width
    // ("Three" = 5 characters at the ambient 17 pt font) plus the
    // audit fix's 8 dp inset on each side, scaled with the effective
    // text scale.
    let base_basis = 5.0 * base_font_size * 0.55 + 16.0;
    for value in 0..3 {
        let segment = child_with(&app, control, CupertinoControlPart::Segment(value));
        let Val::Px(basis) = node(&app, segment).flex_basis else {
            panic!("classic segment basis must be px");
        };
        approx(basis, base_basis, 1e-3, "spawn intrinsic basis");
    }

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    app.update();
    let scaled_font = base_font_size * 2.0;
    let scaled_basis = 5.0 * scaled_font * 0.55 + 16.0;
    for value in 0..3 {
        let segment = child_with(&app, control, CupertinoControlPart::Segment(value));
        let Val::Px(basis) = node(&app, segment).flex_basis else {
            panic!("classic segment basis must be px");
        };
        approx(basis, scaled_basis, 1e-3, "scaled intrinsic basis");
        assert_eq!(
            app.world()
                .entity(segment)
                .get::<TextFont>()
                .map(|f| f.font_size),
            Some(FontSize::Px(scaled_font))
        );
    }
}

#[test]
fn sliding_text_scale_updates_intrinsic_label_widths_and_basis() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "BBB"), (30, "C")], Some(10))
            .proportional_width(true)
            .spawn(commands, parent, theme)
    });
    let spawn_widths = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .label_widths
        .clone();
    let spawn_expected = [
        2.0f32.mul_add(10.0, 1.0 * 13.0 * 0.55),
        2.0f32.mul_add(10.0, 3.0 * 13.0 * 0.55),
        2.0f32.mul_add(10.0, 1.0 * 13.0 * 0.55),
    ];
    for (index, expected) in spawn_expected.into_iter().enumerate() {
        approx(spawn_widths[index], expected, 1e-3, "spawn label width");
    }

    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .text_scale = 2.0;
    app.update();
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .clone();
    let scaled_expected = [
        2.0f32.mul_add(10.0, 1.0 * 26.0 * 0.55),
        2.0f32.mul_add(10.0, 3.0 * 26.0 * 0.55),
        2.0f32.mul_add(10.0, 1.0 * 26.0 * 0.55),
    ];
    for (index, expected) in scaled_expected.into_iter().enumerate() {
        approx(
            state.label_widths[index],
            expected,
            1e-3,
            "scaled label width",
        );
        approx(
            state.segment_width_at(index),
            expected,
            1e-3,
            "scaled proportional width",
        );
        let segment = child_with(
            &app,
            control,
            CupertinoControlPart::SlidingSegment([10_u32, 20, 30][index]),
        );
        let Val::Px(basis) = node(&app, segment).flex_basis else {
            panic!("sliding segment basis must be px");
        };
        approx(basis, expected, 1e-3, "scaled layout basis");
    }
}

#[test]
fn sliding_measured_text_layout_refreshes_label_width() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "BBB"), (30, "C")], Some(10))
            .proportional_width(true)
            .spawn(commands, parent, theme)
    });
    let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(20));
    app.world_mut().entity_mut(segment).insert(TextLayoutInfo {
        size: Vec2::new(77.0, 13.0),
        scale_factor: 1.0,
        ..TextLayoutInfo::default()
    });
    app.update();
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    // Measured label width + 2 × 10 dp minimum padding.
    approx(state.label_widths[1], 97.0, 1e-3, "measured label width");
    let Val::Px(basis) = node(&app, segment).flex_basis else {
        panic!("sliding segment basis must be px");
    };
    approx(basis, 97.0, 1e-3, "measured basis");
}

// ── CUP-16/17: tight parent without authored width ────────────────────

#[test]
fn tight_parent_without_authored_width_scales_segments_evenly_up() {
    let mut app = test_app_with_ui();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(600.0),
            height: Val::Px(200.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..Node::default()
        })
        .id();
    let sliding = CupertinoSlidingSegmentedControl::new(
        [(10, "A"), (20, "BBB"), (30, "C")],
        Some(10),
    )
    .spawn(&mut commands, parent, &theme);
    let classic = CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
        .spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    for _ in 0..6 {
        app.update();
    }

    // The stretched column parent resolves both roots wider than their
    // intrinsic widths despite no authored `.width()`.
    let sliding_state = app
        .world()
        .entity(sliding)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .clone();
    assert!(
        sliding_state.width_is_tight,
        "sliding tightness derives from the resolved layout width"
    );
    approx(
        computed_size(&app, sliding).x,
        600.0,
        1.0,
        "stretched sliding root",
    );
    approx(sliding_state.width, 600.0, 1.0, "adopted sliding width");
    let sliding_share = (sliding_state.width - 6.0 - 2.0) / 3.0;
    assert!(
        sliding_share > 41.45,
        "segments upscale beyond the widest intrinsic label"
    );
    for (index, value) in [10_u32, 20, 30].into_iter().enumerate() {
        approx(
            sliding_state.segment_width_at(index),
            sliding_share,
            1e-3,
            "equal tight share",
        );
        let segment = child_with(&app, sliding, CupertinoControlPart::SlidingSegment(value));
        let Val::Px(basis) = node(&app, segment).flex_basis else {
            panic!("sliding segment basis must be px");
        };
        approx(
            basis,
            sliding_share,
            1e-3,
            "sliding basis follows tight share",
        );
    }

    let classic_state = app
        .world()
        .entity(classic)
        .get::<bevy_ui_cupertino::components::selection::CupertinoSegmentedControlState>()
        .expect("classic state")
        .clone();
    assert!(
        classic_state.width_is_tight,
        "classic tightness derives from the resolved layout width"
    );
    let classic_root = computed_size(&app, classic).x;
    approx(
        classic_state.width,
        classic_root,
        1.0,
        "adopted classic width",
    );
    let classic_share = (classic_state.width - 2.0) / 3.0;
    assert!(
        classic_share > 46.75,
        "classic segments upscale beyond the widest intrinsic label"
    );
    for value in 0..3 {
        let segment = child_with(&app, classic, CupertinoControlPart::Segment(value));
        let Val::Px(basis) = node(&app, segment).flex_basis else {
            panic!("classic segment basis must be px");
        };
        approx(
            basis,
            classic_share,
            1e-3,
            "classic basis follows tight share",
        );
    }
}

#[test]
fn sliding_proportional_without_authored_width_upscales_in_tight_parent() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "BBB"), (30, "C")], Some(10))
            .proportional_width(true)
            .spawn(commands, parent, theme)
    });
    // A resolved width wider than the intrinsic sum stands in for a
    // stretched/tight parent constraint without an authored `.width()`.
    fake_root_layout(&mut app, control, 400.0, 32.0);
    app.update();
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .clone();
    assert!(state.width_is_tight);
    approx(state.width, 400.0, 1e-4, "adopted width");
    let total: f32 = state.label_widths.iter().sum();
    let available = 400.0 - 6.0 - 2.0;
    let scale = available / total;
    assert!(scale > 1.0, "tight parent upscales proportional widths");
    for (index, value) in [10_u32, 20, 30].into_iter().enumerate() {
        let expected = state.label_widths[index] * scale;
        assert!(expected > state.label_widths[index]);
        approx(
            state.segment_width_at(index),
            expected,
            1e-3,
            "upscaled proportional width",
        );
        let segment = child_with(&app, control, CupertinoControlPart::SlidingSegment(value));
        let Val::Px(basis) = node(&app, segment).flex_basis else {
            panic!("sliding segment basis must be px");
        };
        approx(basis, expected, 1e-3, "upscaled proportional basis");
    }
}

// ── CUP-61: continuous same-segment drag preserves velocity ───────────

#[test]
fn sliding_same_segment_drag_moves_preserve_spring_velocity() {
    let mut app = selection_test_app();
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(10, "A"), (20, "B"), (30, "C")], Some(10))
            .width(176.0)
            .spawn(commands, parent, theme)
    });
    {
        let mut state = app
            .world_mut()
            .get_mut::<CupertinoSlidingSegmentedControlState>(control)
            .expect("sliding state");
        assert!(state.select_index(2));
        assert!(state.advance(0.02, false));
        assert!(
            state.thumb_spring.left.velocity > 0.0,
            "thumb spring moving towards segment 2"
        );
    }
    let velocity_before = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .thumb_spring
        .left
        .velocity;
    // Segment 2 spans [117, 173] at width 176: drag inside it (thumb
    // drag since segment 2 is highlighted) must not restart the spring.
    drag_at(&mut app, control, 130.0, 0.0);
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    approx(
        state.thumb_spring.left.velocity,
        velocity_before,
        1e-6,
        "same-segment drag keeps spring velocity",
    );

    // Crossing onto another segment is a real highlight change and
    // restarts the spring at rest (Flutter `onHighlightChangedByGesture`).
    drag_at(&mut app, control, 80.0, -50.0);
    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    assert_eq!(state.thumb_spring.left.velocity, 0.0);
    let expected_target = state.thumb_target_for(1);
    approx(
        state.thumb_spring.left.target,
        expected_target,
        1e-3,
        "target follows the new highlight segment",
    );
}
