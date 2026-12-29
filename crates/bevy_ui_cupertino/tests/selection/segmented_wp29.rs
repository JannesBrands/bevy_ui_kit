//! Wave 29 / WP-29-1 segmented-quality tests: CUP-16/17 tight-parent
//! layout widths without an authored width and `TextScale` intrinsic
//! bases, plus CUP-61 continuous same-segment drags preserving the
//! thumb spring velocity.
#![allow(clippy::suboptimal_flops)]
#![allow(clippy::module_name_repetitions)]

use super::helpers::fake_root_layout;
use bevy::math::Vec2;
use bevy::text::{FontSize, TextFont, TextLayoutInfo};
use bevy::ui::{AlignItems, FlexDirection, Node, Val};

use bevy_ui_cupertino::components::selection::{
    CupertinoControlPart, CupertinoSegmentedControl, CupertinoSlidingSegmentedControl,
    CupertinoSlidingSegmentedControlState, SlidingSegmentMeasureProbe,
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
    // ("Three" = 5 characters at the ambient 17 pt font), scaled
    // with the effective text scale.
    let base_basis = 5.0 * base_font_size * 0.55;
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
    let scaled_basis = 5.0 * scaled_font * 0.55;
    for value in 0..3 {
        let segment = child_with(&app, control, CupertinoControlPart::Segment(value));
        let Val::Px(basis) = node(&app, segment).flex_basis else {
            panic!("classic segment basis must be px");
        };
        approx(basis, scaled_basis, 1e-3, "scaled intrinsic basis");
        assert_eq!(
            app.world()
                .entity(super::segment_label(&app, segment))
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

// ── Loose shrink adoption (tight check reads the laid-out basis) ─────

#[test]
fn classic_loose_basis_adopts_measured_intrinsic_below_spawn_approximation() {
    // With the real Inter font the widest label ("Three", 45 dp
    // measured) is narrower than the spawn approximation
    // (5 chars x 0.55 x 17 = 46.75 dp). A loose shrink-wrapped
    // control must adopt the measured basis and stay loose: reading
    // tightness against the just-shrunk basis would see the stale
    // wider layout as a parent stretch and lock the approximation.
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec(),
        ));
    let mut theme = app.world().resource::<CupertinoThemeData>().clone();
    theme.text_theme.text.font_family = Some(font);
    app.insert_resource(theme);
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
            .spawn(commands, parent, theme)
    });
    for _ in 0..5 {
        app.update();
    }

    let state = app
        .world()
        .entity(control)
        .get::<bevy_ui_cupertino::components::selection::CupertinoSegmentedControlState>()
        .expect("classic state")
        .clone();
    assert!(
        !state.width_is_tight,
        "a loose shrink-wrapped control must not read as tight"
    );
    let widest = child_with(&app, control, CupertinoControlPart::Segment(2));
    let measured = app
        .world()
        .entity(super::segment_label(&app, widest))
        .get::<TextLayoutInfo>()
        .expect("widest layout")
        .size
        .x;
    let Val::Px(basis) = node(&app, widest).flex_basis else {
        panic!("classic segment basis must be px");
    };
    approx(
        basis,
        measured,
        1.0,
        "loose basis adopts measured intrinsic",
    );
    approx(
        computed_size(&app, control).x,
        basis * 3.0,
        2.0,
        "loose root shrink-wraps to the adopted basis",
    );
}

// ── Narrow tight parent: labels wrap like Flutter's child Text ───────

#[test]
fn classic_narrow_tight_parent_wraps_long_label_and_grows() {
    // Flutter lays the child out at the clamped segment width
    // (`_calculateChildSize` caps at `maxWidth / childCount`): a
    // two-word label wraps onto two lines and the control height
    // follows the taller wrapped child.
    let mut app = test_app_with_ui();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(120.0),
            height: Val::Px(200.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            ..Node::default()
        })
        .id();
    let classic = CupertinoSegmentedControl::new(
        [(0, "One Two"), (1, "Three"), (2, "Four")],
        Some(0),
    )
    .spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    for _ in 0..6 {
        app.update();
    }

    let state = app
        .world()
        .entity(classic)
        .get::<bevy_ui_cupertino::components::selection::CupertinoSegmentedControlState>()
        .expect("classic state");
    assert!(state.width_is_clamped, "120dp parent clamps the control");
    let seg0 = child_with(&app, classic, CupertinoControlPart::Segment(0));
    let layout = app
        .world()
        .entity(super::segment_label(&app, seg0))
        .get::<TextLayoutInfo>()
        .expect("seg0 layout");
    let max_line = layout
        .glyphs
        .iter()
        .map(|glyph| glyph.line_index)
        .max()
        .expect("glyphs");
    assert_eq!(max_line, 1, "two-word label wraps onto two lines at 40dp");
    assert!(
        computed_size(&app, classic).y > 28.0,
        "wrapped label grows the control past the 28dp floor: {:?}",
        computed_size(&app, classic)
    );
}

// ── Hidden w600 probe + loose-parent clamp ───────────────────────────

#[test]
fn sliding_label_widths_come_from_w600_probe_not_painted_w500() {
    // Flutter sizes segments from the hidden w600 child's intrinsic
    // width (IndexedStack). With real Inter the w600 "Three" measure
    // is wider than the painted w500 measure by ~0.6dp; the label
    // widths must follow the probe, not the painted layout.
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec(),
        ));
    let mut theme = app.world().resource::<CupertinoThemeData>().clone();
    theme.text_theme.text.font_family = Some(font);
    app.insert_resource(theme);
    let control = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
            .spawn(commands, parent, theme)
    });
    for _ in 0..6 {
        app.update();
    }

    let state = app
        .world()
        .entity(control)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .clone();
    let seg2 = child_with(&app, control, CupertinoControlPart::SlidingSegment(2));
    let painted = app
        .world()
        .entity(seg2)
        .get::<TextLayoutInfo>()
        .expect("seg2 layout");
    let painted_last_glyph_x = painted.glyphs.last().expect("painted glyphs").position.x;
    // The probe for value 2 carries the same label at w600.
    let mut probe_query = app
        .world_mut()
        .query_filtered::<bevy::ecs::entity::Entity, bevy::ecs::query::With<SlidingSegmentMeasureProbe>>();
    let probe_entity = probe_query
        .iter(app.world())
        .find(|entity| {
            app.world()
                .entity(*entity)
                .get::<SlidingSegmentMeasureProbe>()
                .is_some_and(|probe| probe.0 == 2)
        })
        .expect("probe for segment 2");
    let probe_layout = app
        .world()
        .entity(probe_entity)
        .get::<TextLayoutInfo>()
        .expect("probe layout");
    let probe_last_glyph_x = probe_layout.glyphs.last().expect("probe glyphs").position.x;
    assert!(
        probe_last_glyph_x > painted_last_glyph_x + 0.3,
        "probe w600 last glyph x {probe_last_glyph_x} must pass painted w500 {painted_last_glyph_x}"
    );
    approx(
        state.label_widths[2],
        probe_layout.size.x + 20.0,
        0.6,
        "label width follows the w600 probe measure",
    );
}

#[test]
fn sliding_loose_narrow_parent_clamps_without_spiralling() {
    // A loose parent narrower than the intrinsic total clamps the
    // control (Flutter caps segment widths at the available share):
    // the root fits the parent and widths stay put over frames.
    let mut app = test_app_with_ui();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands
        .spawn(Node {
            width: Val::Px(120.0),
            height: Val::Px(200.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            ..Node::default()
        })
        .id();
    let sliding =
        CupertinoSlidingSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
            .spawn(&mut commands, parent, &theme);
    app.world_mut().flush();
    for _ in 0..6 {
        app.update();
    }

    let root_width = computed_size(&app, sliding).x;
    assert!(
        root_width <= 120.5,
        "clamped control fits the 120dp parent, got {root_width}"
    );
    let state = app
        .world()
        .entity(sliding)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .clone();
    assert!(state.width_is_clamped, "resolved narrower than intrinsic");
    let share = (120.0 - 6.0 - 2.0) / 3.0;
    for index in 0..3 {
        approx(state.segment_width_at(index), share, 1.0, "clamped share");
    }
    let widths_before: Vec<f32> = (0..3).map(|i| state.segment_width_at(i)).collect();
    for _ in 0..10 {
        app.update();
    }
    let state = app
        .world()
        .entity(sliding)
        .get::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state");
    for (index, before) in widths_before.iter().enumerate() {
        approx(
            state.segment_width_at(index),
            *before,
            0.01,
            "clamped widths are stable (no shrink spiral)",
        );
    }
}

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
    let classic_share = classic_state.width / 3.0;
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

// ── Segment label weights on the real spawn path ─────────────────────

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one spawn-path scenario: spawn, theme change, selection lerp, and idle stability"
)]
fn sliding_and_classic_label_weights_survive_spawn_and_theme_change() {
    // Flutter paints the sliding highlighted label at w600 and the
    // others at w500 from the first frame (the hidden probe child
    // always at w600, `sliding_segmented_control.dart:205-232`), and
    // the classic labels at the ambient text weight (the inherited
    // `DefaultTextStyle`, w400 by default). Both must survive the
    // first frames and a theme change (which re-projects fonts).
    use super::common::tick;
    use bevy::app::App;
    use std::time::Duration;
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Inter-Variable.ttf").to_vec(),
        ));
    let mut theme = app.world().resource::<CupertinoThemeData>().clone();
    theme.text_theme.text.font_family = Some(font);
    app.insert_resource(theme);
    let sliding = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSlidingSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
            .spawn(commands, parent, theme)
    });
    let classic = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSegmentedControl::new([(0, "One"), (1, "Two"), (2, "Three")], Some(0))
            .spawn(commands, parent, theme)
    });
    for _ in 0..6 {
        app.update();
    }
    let sliding_weight = |app: &App, value: u32| -> u16 {
        let entity = child_with(app, sliding, CupertinoControlPart::SlidingSegment(value));
        app.world()
            .entity(entity)
            .get::<TextFont>()
            .expect("sliding segment font")
            .weight
            .0
    };
    let classic_weight = |app: &App, value: u32| -> u16 {
        let segment = child_with(app, classic, CupertinoControlPart::Segment(value));
        let label = super::segment_label(app, segment);
        app.world()
            .entity(label)
            .get::<TextFont>()
            .expect("classic label font")
            .weight
            .0
    };
    let probe_weights = |app: &mut App| -> Vec<u16> {
        let mut query = app.world_mut().query_filtered::<
            bevy::ecs::entity::Entity,
            bevy::ecs::query::With<SlidingSegmentMeasureProbe>,
        >();
        let mut by_value: Vec<(u32, u16)> = query
            .iter(app.world())
            .map(|entity| {
                let probe = app
                    .world()
                    .entity(entity)
                    .get::<SlidingSegmentMeasureProbe>()
                    .expect("probe");
                let weight = app
                    .world()
                    .entity(entity)
                    .get::<TextFont>()
                    .expect("probe font")
                    .weight
                    .0;
                (probe.0, weight)
            })
            .collect();
        by_value.sort_by_key(|(value, _)| *value);
        by_value.into_iter().map(|(_, weight)| weight).collect()
    };
    assert_eq!(
        (
            sliding_weight(&app, 0),
            sliding_weight(&app, 1),
            sliding_weight(&app, 2)
        ),
        (600, 500, 500),
        "selected sliding label at w600, the rest at w500 after the first frames"
    );
    assert_eq!(
        probe_weights(&mut app),
        vec![600, 600, 600],
        "hidden probes stay at w600"
    );
    assert_eq!(
        (
            classic_weight(&app, 0),
            classic_weight(&app, 1),
            classic_weight(&app, 2)
        ),
        (400, 400, 400),
        "classic labels carry the ambient w400"
    );

    // Theme change: the ambient text weight moves to w500 and the
    // scale changes, so every font projection re-runs. Sliding
    // weights are state-owned and must not move; classic follows
    // the ambient style like Flutter's inherited DefaultTextStyle.
    let mut theme = app.world().resource::<CupertinoThemeData>().clone();
    theme.text_theme.text.font_weight = 500;
    theme.text_scale = 1.25;
    app.insert_resource(theme);
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(
        (
            sliding_weight(&app, 0),
            sliding_weight(&app, 1),
            sliding_weight(&app, 2)
        ),
        (600, 500, 500),
        "sliding weights survive the theme-change projection"
    );
    assert_eq!(
        probe_weights(&mut app),
        vec![600, 600, 600],
        "probe weights survive the theme-change projection"
    );
    assert_eq!(
        (
            classic_weight(&app, 0),
            classic_weight(&app, 1),
            classic_weight(&app, 2)
        ),
        (500, 500, 500),
        "classic labels follow the new ambient weight"
    );

    // Selection change: Flutter lerps the weight over 200 ms
    // (`AnimatedDefaultTextStyle`); at 100 ms the newly selected
    // label is between w500 and w600 and the deselected one is
    // already lighter, then both settle.
    app.world_mut()
        .entity_mut(sliding)
        .get_mut::<CupertinoSlidingSegmentedControlState>()
        .expect("sliding state")
        .select_index(1);
    tick(&mut app, Duration::from_millis(100));
    let mid_new = sliding_weight(&app, 1);
    let mid_old = sliding_weight(&app, 0);
    assert!(
        (540..600).contains(&mid_new),
        "newly selected weight at 100 ms is mid-lerp, got {mid_new}"
    );
    assert!(
        (500..560).contains(&mid_old),
        "deselected weight at 100 ms is already lighter, got {mid_old}"
    );
    assert_eq!(
        sliding_weight(&app, 2),
        500,
        "unhighlighted segment stays w500"
    );
    tick(&mut app, Duration::from_millis(150));
    assert_eq!(
        (
            sliding_weight(&app, 0),
            sliding_weight(&app, 1),
            sliding_weight(&app, 2)
        ),
        (500, 600, 500),
        "weights settle after the 200 ms lerp"
    );
    // Idle at rest: no further writes (weights stable over frames).
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(
        (
            sliding_weight(&app, 0),
            sliding_weight(&app, 1),
            sliding_weight(&app, 2)
        ),
        (500, 600, 500),
        "settled weights are stable at rest"
    );
}
