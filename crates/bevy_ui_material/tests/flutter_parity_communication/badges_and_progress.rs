use super::common::{
    a11y_meta, assert_px, background_token, border_token, children_of, current_theme, node,
    spawn_widget_frame, test_app_with_communication, text_token,
};
use super::{arc_paints, elevation_level};

use bevy::prelude::{Text, Val};
use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::text::{FontSize, TextFont};

use bevy::ui::BorderRadius;
use bevy_ui_material::components::communication::{
    CIRCULAR_PROGRESS_SIZE_2024_DP, CIRCULAR_TRACK_PADDING_2024_DP, DEFAULT_TRACK_HEIGHT_DP,
    INDETERMINATE_DURATION_SECS, LARGE_BADGE_SIZE_DP, LINEAR_TRACK_RADIUS_2024_DP,
    MAX_BADGE_LABEL_CHARS, Md3Badge, Md3BadgeAlignment, Md3BadgePhysicalCorner, Md3BadgeState,
    Md3LoadingIndicator, Md3ProgressEndStop, Md3ProgressIndicator, Md3ProgressShape,
    Md3ProgressState, Md3ProgressStrokeAlign, Md3RefreshIndicator, SMALL_BADGE_DIAMETER_DP,
    WAVE_DURATION_SECS, WAVE_INDETERMINATE_FILL_DURATION_SECS,
};

use bevy_ui_material::foundations::elevation::ElevationLevel;

use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole};

use bevy_ui_material::{LayoutDirection, Md3ArcCapMode, Md3Theme, SemanticToken};

/// Ports `test/badge_test.dart` › `Large Badge defaults`.
#[test]
fn badge_large_defaults_match_flutter() {
    let mut app = test_app_with_communication();
    let scheme = current_theme(&app).color_scheme();
    let badge = Md3Badge::large("0");
    let state = badge.clone().build();

    assert_eq!(state.label(), Some("0"));
    assert_eq!(state.char_count(), 1);
    assert!((state.diameter_dp() - LARGE_BADGE_SIZE_DP).abs() < 1e-3);
    assert_eq!(Md3BadgeState::badge_token(), SemanticToken::Error);
    assert_eq!(Md3BadgeState::text_token(), SemanticToken::OnError);
    assert_eq!(Md3BadgeState::badge_color(&scheme), scheme.error);
    assert_eq!(Md3BadgeState::text_color(&scheme), scheme.on_error);

    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        badge.spawn(commands, parent, active_theme)
    });
    let layout = node(&app, entity);
    // `min_height`, not a tight height: the stadium grows with taller
    // intrinsic text (`badge.dart:443-445`).
    assert_px(layout.min_height, LARGE_BADGE_SIZE_DP);
    assert_eq!(layout.height, Val::Auto);
    assert_px(layout.min_width, LARGE_BADGE_SIZE_DP);
    assert_px(layout.padding.left, 4.0);
    assert_px(layout.padding.right, 4.0);
    assert_eq!(layout.border_radius, BorderRadius::all(Val::Px(8.0)));
    assert_eq!(background_token(&app, entity), Some(SemanticToken::Error));

    let label = children_of(&app, entity)
        .into_iter()
        .find(|child| app.world().get::<Text>(*child).is_some())
        .expect("badge label text");
    let font = app.world().get::<TextFont>(label).expect("label font");
    let FontSize::Px(pixel_size) = font.font_size else {
        panic!("badge label is not sized in pixels");
    };
    assert!((pixel_size - 11.0).abs() < 1e-3);
    assert_eq!(text_token(&app, label), Some(SemanticToken::OnError));
}

/// Ports `test/badge_test.dart` › `Small Badge defaults`.
#[test]
fn badge_small_defaults_match_flutter() {
    let mut app = test_app_with_communication();
    let state = Md3Badge::small().build();
    assert!(state.is_dot());
    assert!(state.label().is_none());
    assert_eq!(state.char_count(), 0);
    assert!((state.diameter_dp() - SMALL_BADGE_DIAMETER_DP).abs() < 1e-3);

    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Badge::small().spawn(commands, parent, active_theme)
    });
    let layout = node(&app, entity);
    assert_px(layout.width, SMALL_BADGE_DIAMETER_DP);
    assert_px(layout.height, SMALL_BADGE_DIAMETER_DP);
    assert_eq!(layout.border_radius, BorderRadius::all(Val::Px(3.0)));
    assert_eq!(background_token(&app, entity), Some(SemanticToken::Error));
    assert!(children_of(&app, entity).is_empty());
}

/// Ports `test/badge_test.dart` › `Badge.count` and
/// `Badge.count maxCount limits displayed value` (default `maxCount` 999).
#[test]
fn badge_count_caps_at_999() {
    assert_eq!(Md3Badge::count(0).build().label(), Some("0"));
    assert_eq!(Md3Badge::count(42).build().label(), Some("42"));
    assert_eq!(Md3Badge::count(999).build().label(), Some("999"));

    let capped = Md3Badge::count(1_000).build();
    assert_eq!(capped.label(), Some("999+"));
    assert_eq!(capped.char_count(), MAX_BADGE_LABEL_CHARS);
    assert_eq!(Md3Badge::count(u32::MAX).build().label(), Some("999+"));
}

/// Ports `test/badge_test.dart` › `Badge.count maxCount limits displayed value`
/// for the custom `maxCount: 99` branch.
#[test]
fn badge_count_honours_custom_max_count() {
    assert_eq!(
        Md3Badge::count(100).max_count(99).build().label(),
        Some("99+")
    );
    assert_eq!(
        Md3Badge::count(99).max_count(99).build().label(),
        Some("99")
    );
    assert_eq!(
        Md3Badge::count(u32::MAX).max_count(999).build().label(),
        Some("999+")
    );
    assert_eq!(Md3Badge::count(5).max_count(0).build().label(), Some("1+"));
}

/// Ports `test/badge_test.dart` › `Large Badge defaults` (the badge is stacked
/// over its child at `AlignmentDirectional.topEnd` with an offset).
#[test]
fn badge_large_uses_flutter_top_end_offset() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Badge::large("0").spawn(commands, parent, active_theme)
    });
    let layout = node(&app, entity);
    assert_ne!(layout.top, Val::Auto);
    assert_ne!(layout.left, Val::Auto);
}

/// Ports `test/progress_indicator_test.dart` › `LinearProgressIndicator custom
/// minHeight` and the Material 3 track and indicator color defaults.
#[test]
fn linear_progress_defaults_match_flutter() {
    let app = test_app_with_communication();
    let scheme = current_theme(&app).color_scheme();
    let state = Md3ProgressIndicator::linear().determinate(0.25).build();

    assert_eq!(state.shape, Md3ProgressShape::Linear);
    assert!(!state.is_indeterminate());
    assert!((state.value().expect("determinate value") - 0.25).abs() < 1e-3);
    assert_eq!(state.percent(), Some(25));
    assert!((state.fill_fraction() - 0.25).abs() < 1e-3);
    assert!((state.track_height_dp - DEFAULT_TRACK_HEIGHT_DP).abs() < 1e-3);
    assert_eq!(
        Md3ProgressState::track_token(),
        SemanticToken::SecondaryContainer
    );
    assert_eq!(Md3ProgressState::indicator_token(), SemanticToken::Primary);
    assert_eq!(Md3ProgressState::indicator_color(&scheme), scheme.primary);
}

/// Ports `test/progress_indicator_test.dart` › `LinearProgressIndicator paint
/// (LTR)` (a full-width track with a value-proportional fill). The default
/// 2023 style has no border radius (Flutter's `null` radius paints a plain
/// rectangle, `progress_indicator.dart:1555-1569`); the post-2023 style
/// rounds by 2 dp (`progress_indicator.dart:1627`, covered by
/// `linear_progress_post2023_track_segment_and_flush_stop` below).
#[test]
fn linear_progress_spawns_four_dp_squared_track_in_2023_style() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.25)
            .spawn(commands, parent, active_theme)
    });
    let layout = node(&app, entity);
    // Loose constraints: min-height floor + min-width fill, never tight
    // (`progress_indicator.dart:623-624`).
    assert_px(layout.min_height, DEFAULT_TRACK_HEIGHT_DP);
    assert_eq!(layout.height, Val::Auto);
    assert_eq!(layout.width, Val::Auto);
    assert_eq!(layout.min_width, Val::Percent(100.0));
    assert_eq!(
        layout.border_radius,
        BorderRadius::all(Val::Px(0.0)),
        "2023 style: no linear border radius"
    );
    assert_eq!(
        background_token(&app, entity),
        Some(SemanticToken::SecondaryContainer)
    );

    let fill = children_of(&app, entity)
        .into_iter()
        .next()
        .expect("active indicator fill");
    assert_eq!(node(&app, fill).width, Val::Percent(25.0));
    assert_eq!(node(&app, fill).height, Val::Percent(100.0));
    assert_eq!(background_token(&app, fill), Some(SemanticToken::Primary));
}

/// Ports `test/progress_indicator_test.dart` › `LinearProgressIndicator clamps
/// value`.
#[test]
fn linear_progress_clamps_values() {
    let high = Md3ProgressIndicator::linear().determinate(1.5).build();
    assert!((high.value().expect("clamped high") - 1.0).abs() < 1e-3);
    assert_eq!(high.percent(), Some(100));

    let low = Md3ProgressIndicator::linear().determinate(-0.5).build();
    assert!((low.value().expect("clamped low") - 0.0).abs() < 1e-3);
    assert_eq!(low.percent(), Some(0));

    let mut repaired = Md3ProgressIndicator::linear().determinate(0.5).build();
    repaired.set_value(f32::NAN);
    assert!((repaired.value().expect("repaired value") - 0.0).abs() < 1e-3);
}

/// Ports `test/progress_indicator_test.dart` › `LinearProgressIndicator
/// indeterminate (LTR)` and the reduced-motion quarter-cycle fallback.
#[test]
fn linear_progress_indeterminate_advances_phase() {
    let mut state = Md3ProgressIndicator::linear().indeterminate().build();
    assert!(state.is_indeterminate());
    assert!(state.value().is_none());
    assert!(state.percent().is_none());

    state.advance(INDETERMINATE_DURATION_SECS / 2.0, false);
    assert!((state.phase - 0.5).abs() < 1e-3);
    assert!((state.fill_fraction() - state.phase).abs() < 1e-3);
    assert!(state.wave_phase > 0.0);

    state.advance(INDETERMINATE_DURATION_SECS * 10.0, false);
    assert!(state.phase < 1.0);

    let mut reduced = Md3ProgressIndicator::linear().indeterminate().build();
    reduced.advance(1.0, true);
    assert!((reduced.phase - 0.25).abs() < 1e-3);
    assert!(reduced.wave_phase.abs() < 1e-3);
}

/// Pins the gallery wavy reference (`communication.dart:573-575,582,619-622,692`):
/// determinate `wavePhase` is pinned at `0.0` and the fill is the value;
/// indeterminate runs the `1800 ms` controller with
/// `fill = (controller * 1800 / 1400) % 1.0`, so the value sweeps `0.0..1.0`
/// linearly every `1400 ms` and wraps, while the wave phase cycles over
/// `1800 ms`. (Stock material_ui 1.12.0 ships no wavy linear widget; the
/// gallery's custom painter is the reference the screenshots capture.)
#[test]
fn linear_wavy_progress_determinate_static_indeterminate_sweeps_and_wraps() {
    let mut determinate = Md3ProgressIndicator::linear()
        .determinate(0.65)
        .wavy()
        .with_track_height(6.0)
        .build();
    determinate.advance(0.9, false);
    determinate.advance(1.4, false);
    assert_eq!(determinate.wave_phase, 0.0);
    assert_eq!(determinate.effective_wave_phase(), 0.0);
    assert_eq!(determinate.wave_fill_fraction(false), Some(0.65));

    let mut indeterminate = Md3ProgressIndicator::linear()
        .indeterminate()
        .wavy()
        .with_track_height(6.0)
        .build();
    indeterminate.advance(0.7, false);
    assert!((indeterminate.effective_wave_phase() - 0.7 / 1.8).abs() < 1e-3);
    assert!(
        (indeterminate.wave_fill_fraction(false).expect("fill") - 0.5).abs() < 1e-3,
        "half a fill sweep at 0.7s"
    );
    indeterminate.advance(0.7, false);
    let wrapped_fill = indeterminate
        .wave_fill_fraction(false)
        .expect("fill at wrap");
    assert!(
        wrapped_fill < 1e-3 || (1.0 - wrapped_fill) < 1e-3,
        "fill wraps at {}s, got {wrapped_fill}",
        WAVE_INDETERMINATE_FILL_DURATION_SECS
    );
    assert!(
        (indeterminate.effective_wave_phase()
            - WAVE_INDETERMINATE_FILL_DURATION_SECS / WAVE_DURATION_SECS)
            .abs()
            < 1e-3,
        "wave phase keeps its own 1800ms cycle across the fill wrap"
    );
    indeterminate.advance(0.35, false);
    assert!(
        (indeterminate.wave_fill_fraction(false).expect("fill") - 0.25).abs() < 1e-3,
        "fill restarts its sweep after the wrap"
    );

    let mut reduced = Md3ProgressIndicator::linear()
        .indeterminate()
        .wavy()
        .build();
    reduced.advance(1.0, true);
    assert_eq!(reduced.effective_wave_phase(), 0.0);
    assert_eq!(reduced.wave_fill_fraction(true), None);
}

/// Ports `test/progress_indicator_test.dart` › `CircularProgressIndicator paint
/// colors` and `CircularProgressIndicator clamps value`.
#[test]
fn circular_progress_sweep_matches_value() {
    let quarter = Md3ProgressIndicator::circular().determinate(0.25).build();
    assert_eq!(quarter.shape, Md3ProgressShape::Circular);
    assert!((quarter.circular_sweep_radians() - FRAC_PI_2).abs() < 1e-3);

    let full = Md3ProgressIndicator::circular().determinate(1.0).build();
    assert!((full.circular_sweep_radians() - TAU).abs() < 1e-3);

    let spinning = Md3ProgressIndicator::circular().indeterminate().build();
    assert!(spinning.is_indeterminate());
    assert!((spinning.circular_sweep_radians() - 0.75 * TAU).abs() < 1e-3);
}

/// Ports `test/progress_indicator_test.dart` › `CircularProgressIndicator paint
/// colors` (primary stroke on a transparent ring).
///
/// A determinate ring paints one continuous primary arc layer instead of the
/// quarter-border approximation, so a 50 % value covers exactly half the ring.
#[test]
fn circular_progress_spawns_primary_ring() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .spawn(commands, parent, active_theme)
    });
    let layout = node(&app, entity);
    // Loose minimum (Flutter `constraints` min 36/40 dp,
    // `progress_indicator.dart:1599-1602`), not a tight 36 dp box.
    assert_px(layout.min_width, 36.0);
    assert_px(layout.min_height, 36.0);
    assert_eq!(layout.width, Val::Auto);
    assert_eq!(layout.height, Val::Auto);
    assert_eq!(layout.align_self, bevy::ui::AlignSelf::FlexStart);
    assert_eq!(layout.border_radius, BorderRadius::all(Val::Px(18.0)));
    assert_px(layout.border.left, 0.0);
    assert_px(layout.border.right, 0.0);
    assert_px(layout.border.top, 0.0);
    assert_px(layout.border.bottom, 0.0);
    assert_eq!(background_token(&app, entity), None);
    assert_eq!(border_token(&app, entity), None);
    let paints = arc_paints(&app, entity);
    assert_eq!(paints.len(), 1, "one continuous arc layer");
    assert_eq!(paints[0].token, SemanticToken::Primary);
    assert_eq!(paints[0].color_override, None);
    assert!(
        (paints[0].sweep_radians - std::f32::consts::PI).abs() < 1e-3,
        "50 % covers exactly half the ring, got {} rad",
        paints[0].sweep_radians
    );
    assert_eq!(paints[0].cap_mode, Md3ArcCapMode::Butt);
}

/// Ports the Expressive loading indicator against
/// `test/progress_indicator_test.dart` › `Material3 - Indeterminate
/// CircularProgressIndicator uses expected animation`.
#[test]
fn loading_indicator_cycles_shape_morph() {
    let mut spinner = Md3LoadingIndicator::uncontained().build();
    assert!(spinner.is_active());
    assert!(!spinner.is_contained());
    assert_eq!(spinner.shape_index(), 0);
    spinner.advance(1.0, false);
    assert_eq!(spinner.shape_index(), 1, "second morph 1 s in");
    // Local time 0.35 s into morph 1: the spring is mid-flight.
    assert!(spinner.spring_progress() > 0.5);

    let mut contained = Md3LoadingIndicator::contained().build();
    assert!(contained.is_contained());
    contained.advance(1.0, true);
    assert_eq!(contained.shape_index(), 0);
    assert_eq!(contained.spring_progress(), 0.0);

    let mut paused = Md3LoadingIndicator::uncontained().inactive().build();
    paused.advance(1.0, false);
    assert_eq!(paused.morph_elapsed_secs, 0.0);
    assert_eq!(paused.spring_progress(), 0.0);
}

/// Ports `test/progress_indicator_test.dart` › `CircularProgressIndicator paint
/// colors`: a determinate ring must paint an arc proportional to its value.
#[test]
fn circular_progress_determinate_changes_painted_arc() {
    let mut app = test_app_with_communication();
    let quarter = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.25)
            .spawn(commands, parent, active_theme)
    });
    let full = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::circular()
            .determinate(1.0)
            .spawn(commands, parent, active_theme)
    });
    let quarter_sweep = arc_paints(&app, quarter)[0].sweep_radians;
    let full_sweep = arc_paints(&app, full)[0].sweep_radians;
    assert!(
        (quarter_sweep - FRAC_PI_2).abs() < 1e-3,
        "quarter sweep {quarter_sweep}"
    );
    assert!((full_sweep - TAU).abs() < 1e-3, "full sweep {full_sweep}");
    assert_ne!(quarter_sweep, full_sweep);
}

/// Ports `test/progress_indicator_test.dart` › `Material3 - Default size of
/// CircularProgressIndicator`.
#[test]
fn circular_progress_default_size_is_36_in_flutter() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::circular().spawn(commands, parent, active_theme)
    });
    assert_px(node(&app, entity).min_width, 36.0);
    assert_eq!(node(&app, entity).width, Val::Auto);
}

/// Ports `test/progress_indicator_test.dart` › `LinearProgressIndicator that is
/// determinate gets default a11y value` (value `25`, min `0`, max `100`).
#[test]
fn progress_semantics_use_zero_to_hundred_range() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.25)
            .spawn(commands, parent, active_theme)
    });
    let access = a11y_meta(&app, entity);
    assert_eq!(access.role, Md3A11yRole::ProgressBar);
    let value = access.numeric_value.expect("numeric value");
    assert!((value - 25.0).abs() < 1e-3);
    let maximum = access.numeric_max.expect("numeric maximum");
    assert!((maximum - 100.0).abs() < 1e-3);
}

/// Returns the stop-dot child of a spawned progress indicator, if any.
fn progress_stop_child(
    app: &bevy::app::App,
    parent: bevy::ecs::entity::Entity,
) -> Option<bevy::ecs::entity::Entity> {
    children_of(app, parent)
        .into_iter()
        .find(|child| app.world().get::<Md3ProgressEndStop>(*child).is_some())
}

/// Flutter publishes the percentage rounded (`progress_indicator.dart:146-160`):
/// a 12.5 % value reports `13` in the numeric range, at spawn and after a
/// runtime `set_value`.
#[test]
fn progress_semantics_round_the_percentage() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.125)
            .spawn(commands, parent, active_theme)
    });
    assert_eq!(a11y_meta(&app, entity).numeric_value, Some(13.0));

    app.world_mut()
        .get_mut::<Md3ProgressState>(entity)
        .expect("progress state")
        .set_value(0.375);
    app.update();
    assert_eq!(a11y_meta(&app, entity).numeric_value, Some(38.0));
}

/// Ports the RTL branch of `_LinearProgressIndicatorPainter`
/// (`progress_indicator.dart:223-227,243-246`): the fill mirrors to the
/// trailing edge and the stop dot hugs the left edge flush (the track gap
/// never insets it). Post-2023 the track paints as one segment after the
/// fill plus the 4 dp gap margin (`progress_indicator.dart:266-273`),
/// mirrored in RTL.
#[test]
fn linear_progress_mirrors_fill_and_stop_in_rtl() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.25)
            .year2023(false)
            .spawn(commands, parent, active_theme)
    });
    let fill = children_of(&app, entity)
        .into_iter()
        .find(|child| background_token(&app, *child) == Some(SemanticToken::Primary))
        .expect("fill bar");
    assert_eq!(node(&app, fill).left, Val::Percent(0.0));
    assert_eq!(node(&app, fill).width, Val::Percent(25.0));
    let segment = children_of(&app, entity)
        .into_iter()
        .find(|child| background_token(&app, *child) == Some(SemanticToken::SecondaryContainer))
        .expect("gapped track segment");
    assert_eq!(node(&app, segment).left, Val::Percent(25.0));
    assert_eq!(node(&app, segment).right, Val::Percent(0.0));
    assert_eq!(
        node(&app, segment).margin.left,
        Val::Px(4.0),
        "the ramped gap (value > 1 %) rides as the start margin"
    );
    let stop = progress_stop_child(&app, entity).expect("post-2023 stop dot");
    assert_eq!(
        node(&app, stop).right,
        Val::Px(0.0),
        "LTR stop flush with the trailing edge (no gap inset)"
    );
    assert_eq!(node(&app, stop).left, Val::Auto);

    let mut rtl_app = test_app_with_communication();
    rtl_app
        .world_mut()
        .resource_mut::<Md3Theme>()
        .set_direction(LayoutDirection::Rtl);
    let rtl_entity = spawn_widget_frame(&mut rtl_app, |commands, parent, active_theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.25)
            .year2023(false)
            .spawn(commands, parent, active_theme)
    });
    let rtl_fill = children_of(&rtl_app, rtl_entity)
        .into_iter()
        .find(|child| background_token(&rtl_app, *child) == Some(SemanticToken::Primary))
        .expect("RTL fill bar");
    assert_eq!(node(&rtl_app, rtl_fill).left, Val::Percent(75.0));
    assert_eq!(node(&rtl_app, rtl_fill).width, Val::Percent(25.0));
    let rtl_segment = children_of(&rtl_app, rtl_entity)
        .into_iter()
        .find(|child| background_token(&rtl_app, *child) == Some(SemanticToken::SecondaryContainer))
        .expect("RTL gapped track segment");
    assert_eq!(node(&rtl_app, rtl_segment).left, Val::Percent(0.0));
    assert_eq!(node(&rtl_app, rtl_segment).right, Val::Percent(75.0));
    assert_eq!(node(&rtl_app, rtl_segment).margin.right, Val::Px(4.0));
    assert_eq!(node(&rtl_app, rtl_segment).margin.left, Val::Px(0.0));
    let rtl_stop = progress_stop_child(&rtl_app, rtl_entity).expect("RTL stop dot");
    assert_eq!(node(&rtl_app, rtl_stop).left, Val::Px(0.0));
    assert_eq!(node(&rtl_app, rtl_stop).right, Val::Auto);
}

/// The runtime fill painter mirrors too, not only the spawn: flipping the
/// theme direction and value after spawn repaints the fill from the right
/// (`sync_progress_fill_nodes_system`).
#[test]
fn linear_progress_runtime_painter_mirrors_in_rtl() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.25)
            .spawn(commands, parent, active_theme)
    });
    let fill = children_of(&app, entity)[0];
    assert_eq!(node(&app, fill).left, Val::Percent(0.0));

    app.world_mut()
        .resource_mut::<Md3Theme>()
        .set_direction(LayoutDirection::Rtl);
    app.world_mut()
        .get_mut::<Md3ProgressState>(entity)
        .expect("progress state")
        .set_value(0.5);
    app.update();
    assert_eq!(node(&app, fill).left, Val::Percent(50.0));
    assert_eq!(node(&app, fill).width, Val::Percent(50.0));
}

/// The post-2023 circular track gap shortens the painted arc at its end
/// (`progress_indicator.dart:732-741`): at 50 % with the default 4 dp gap on
/// the 18 dp centreline radius (40 dp box, inside-aligned 4 dp stroke,
/// `progress_indicator.dart:1596-1602,719-721`), the arc layer's sweep is
/// the gap-shortened span with round caps, and the track layer paints the
/// rest past the value with the gap span left unpainted.
#[test]
fn circular_progress_track_gap_shortens_the_arc() {
    let state = Md3ProgressIndicator::circular()
        .determinate(0.5)
        .year2023(false)
        .build();
    assert!((state.effective_size_dp() - 40.0).abs() < 1e-3);
    assert!((state.effective_centreline_radius_dp() - 18.0).abs() < 1e-3);
    let visible = state.circular_visible_fraction().expect("determinate");
    assert!((visible - (0.5 - 4.0 / 18.0 / TAU)).abs() < 1e-3);

    let mut app = test_app_with_communication();
    let gapped = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .year2023(false)
            .spawn(commands, parent, active_theme)
    });
    // Track layer first, then the primary arc layer shortened by the gap
    // with round caps; the track paints the rest past the value.
    let paints = arc_paints(&app, gapped);
    assert_eq!(paints.len(), 2, "track layer plus arc layer");
    let (track, arc) = (&paints[0], &paints[1]);
    assert_eq!(track.token, SemanticToken::SecondaryContainer);
    assert!(
        (track.sweep_radians - std::f32::consts::PI).abs() < 1e-3,
        "track covers the past-value half, got {} rad",
        track.sweep_radians
    );
    assert_eq!(arc.token, SemanticToken::Primary);
    assert_eq!(arc.cap_mode, Md3ArcCapMode::Round, "post-2023 round caps");
    assert!(
        (arc.sweep_radians - visible * TAU).abs() < 1e-3,
        "arc sweep shortened by the gap, got {} rad",
        arc.sweep_radians
    );

    let plain = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .spawn(commands, parent, active_theme)
    });
    let plain_paints = arc_paints(&app, plain);
    assert_eq!(plain_paints.len(), 1, "2023 style has no track layer");
    assert!(
        (plain_paints[0].sweep_radians - std::f32::consts::PI).abs() < 1e-3,
        "2023 style keeps the full arc"
    );
    assert_eq!(plain_paints[0].cap_mode, Md3ArcCapMode::Butt);
}

/// Flutter's circular `constraints`/`strokeWidth` overrides
/// (`progress_indicator.dart:1599-1605`): the ring minimum and the arc
/// stroke follow `with_size`/`with_stroke_width`.
#[test]
fn circular_progress_size_and_stroke_overrides_paint() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .with_size(48.0)
            .with_stroke_width(6.0)
            .spawn(commands, parent, active_theme)
    });
    let layout = node(&app, entity);
    assert_px(layout.min_width, 48.0);
    assert_px(layout.min_height, 48.0);
    assert_eq!(layout.border_radius, BorderRadius::all(Val::Px(24.0)));
    let paints = arc_paints(&app, entity);
    assert_eq!(paints.len(), 1);
    assert!(
        (paints[0].stroke_dp - 6.0).abs() < 1e-3,
        "arc paints the overridden stroke width"
    );
    assert!(
        (paints[0].radius_dp - 24.0).abs() < 1e-3,
        "centreline radius follows the overridden size, got {}",
        paints[0].radius_dp
    );
    assert!(
        (paints[0].sweep_radians - std::f32::consts::PI).abs() < 1e-3,
        "50 % sweep at the overridden size"
    );
}

/// Ports `test/badge_test.dart` › large label: a labelled badge shows its
/// label verbatim and carries no semantics role of its own — the text node
/// speaks (`badge.dart:178-245` has no semantics wrapper).
#[test]
fn badge_large_label_is_verbatim_without_status_role() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Badge::large("ABCDEF").spawn(commands, parent, active_theme)
    });
    assert_eq!(Md3BadgeState::large("ABCDEF").label(), Some("ABCDEF"));
    assert!(
        app.world().get::<Md3A11yMeta>(entity).is_none(),
        "no Status wrapper role that could double-announce with the text"
    );
    let label = children_of(&app, entity)
        .into_iter()
        .find(|child| app.world().get::<Text>(*child).is_some())
        .expect("badge label text");
    assert_eq!(
        app.world().get::<Text>(label).map(|text| text.0.as_str()),
        Some("ABCDEF")
    );
}

/// Directional badge alignment resolves against the reading direction
/// (`badge.dart:225-234,348`): start/end mirror in RTL, corners anchor to
/// the matching physical edge, and the offset stays label-only.
#[test]
fn badge_alignment_resolves_directionally() {
    assert_eq!(
        Md3BadgeAlignment::TopEnd.resolve(LayoutDirection::Ltr),
        Md3BadgePhysicalCorner::TopRight
    );
    assert_eq!(
        Md3BadgeAlignment::TopEnd.resolve(LayoutDirection::Rtl),
        Md3BadgePhysicalCorner::TopLeft
    );
    assert_eq!(
        Md3BadgeAlignment::BottomStart.resolve(LayoutDirection::Rtl),
        Md3BadgePhysicalCorner::BottomRight
    );

    let mut app = test_app_with_communication();
    // TopStart in LTR: physical top-left, shifted right by the 4 dp offset.
    let start = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Badge::large("3")
            .alignment(Md3BadgeAlignment::TopStart)
            .spawn(commands, parent, active_theme)
    });
    assert_eq!(node(&app, start).left, Val::Px(4.0));
    assert_eq!(node(&app, start).top, Val::Px(-4.0));

    // BottomEnd in LTR: physical bottom-right, hanging below the parent.
    let bottom = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Badge::large("3")
            .alignment(Md3BadgeAlignment::BottomEnd)
            .spawn(commands, parent, active_theme)
    });
    assert_eq!(node(&app, bottom).left, Val::Percent(100.0));
    assert_eq!(node(&app, bottom).top, Val::Auto);
    assert_eq!(node(&app, bottom).bottom, Val::Px(-12.0));

    // A small dot ignores the offset entirely (`badge.dart:243`).
    let dot = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Badge::small()
            .alignment(Md3BadgeAlignment::BottomStart)
            .spawn(commands, parent, active_theme)
    });
    assert_eq!(node(&app, dot).left, Val::Px(0.0));
    assert_eq!(node(&app, dot).bottom, Val::Px(-6.0));
}

/// Flutter's `Badge.padding` and label token selection
/// (`badge.dart:99-130,203`): the padding override widens the pill and the
/// text token rebinds the label paint.
#[test]
fn badge_padding_and_text_token_overrides_paint() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3Badge::large("9")
            .padding_dp(10.0)
            .text_token(SemanticToken::TertiaryContainer)
            .spawn(commands, parent, active_theme)
    });
    let layout = node(&app, entity);
    assert_eq!(layout.padding.left, Val::Px(10.0));
    assert_eq!(layout.padding.right, Val::Px(10.0));
    let label = children_of(&app, entity)
        .into_iter()
        .find(|child| app.world().get::<Text>(*child).is_some())
        .expect("badge label text");
    assert_eq!(
        text_token(&app, label),
        Some(SemanticToken::TertiaryContainer)
    );
}

/// WP-17 (M23): the year-aware default matrix. 2023: 36 dp ring, no track
/// padding, centre-aligned stroke, square linear corners
/// (`progress_indicator.dart:1549-1552,1555-1569`). Post-2023: 40 dp ring,
/// 4 dp circular track padding, inside-aligned stroke, 2 dp linear radius
/// (`progress_indicator.dart:1596-1608,1627`). Explicit values win layer by
/// layer in either style.
#[test]
fn progress_year_defaults_matrix() {
    assert!((CIRCULAR_PROGRESS_SIZE_2024_DP - 40.0).abs() < 1e-3);
    assert!((CIRCULAR_TRACK_PADDING_2024_DP - 4.0).abs() < 1e-3);
    assert!((LINEAR_TRACK_RADIUS_2024_DP - 2.0).abs() < 1e-3);

    let y2023 = Md3ProgressIndicator::circular().build();
    assert!((y2023.effective_size_dp() - 36.0).abs() < 1e-3);
    assert!((y2023.effective_circular_track_padding_dp()).abs() < 1e-3);
    assert_eq!(
        y2023.effective_stroke_align(),
        Md3ProgressStrokeAlign::Center
    );
    assert_eq!(Md3ProgressStrokeAlign::Center.factor(), 0.0);
    // Centre-aligned stroke: centreline radius = size / 2.
    assert!((y2023.effective_centreline_radius_dp() - 18.0).abs() < 1e-3);
    assert!((y2023.effective_track_radius_dp()).abs() < 1e-3);
    assert!(
        !y2023.circular_track_active(),
        "2023 paints no circular track"
    );

    let post = Md3ProgressIndicator::circular()
        .determinate(0.5)
        .year2023(false)
        .build();
    assert!((post.effective_size_dp() - 40.0).abs() < 1e-3);
    assert!((post.effective_circular_track_padding_dp() - 4.0).abs() < 1e-3);
    assert_eq!(
        post.effective_stroke_align(),
        Md3ProgressStrokeAlign::Inside
    );
    assert_eq!(Md3ProgressStrokeAlign::Inside.factor(), -1.0);
    // Inside-aligned stroke: centreline radius = (size - stroke) / 2 = 18.
    assert!((post.effective_centreline_radius_dp() - 18.0).abs() < 1e-3);
    assert!((post.effective_track_radius_dp() - 2.0).abs() < 1e-3);
    assert!(post.circular_track_active(), "post-2023 determinate track");

    // An explicit track colour also enables the determinate track in 2023
    // (Flutter's `backgroundColor` wins over the null default).
    let explicit_track = Md3ProgressIndicator::circular()
        .determinate(0.5)
        .with_track_color(bevy::color::Color::BLACK)
        .build();
    assert!(explicit_track.circular_track_active());
    let indeterminate = Md3ProgressIndicator::circular()
        .indeterminate()
        .year2023(false)
        .build();
    assert!(
        !indeterminate.circular_track_active(),
        "indeterminate rings never paint a track (`progress_indicator.dart:1590`)"
    );

    // Explicit overrides win layer by layer, in either style.
    let custom = Md3ProgressIndicator::circular()
        .year2023(false)
        .with_size(36.0)
        .with_circular_track_padding(0.0)
        .with_stroke_align(Md3ProgressStrokeAlign::Center)
        .with_track_radius(0.0)
        .build();
    assert!((custom.effective_size_dp() - 36.0).abs() < 1e-3);
    assert!((custom.effective_circular_track_padding_dp()).abs() < 1e-3);
    assert_eq!(
        custom.effective_stroke_align(),
        Md3ProgressStrokeAlign::Center
    );
    assert!((custom.effective_centreline_radius_dp() - 18.0).abs() < 1e-3);
    assert!((custom.effective_track_radius_dp()).abs() < 1e-3);

    let outside = Md3ProgressIndicator::circular()
        .year2023(false)
        .with_stroke_align_factor(1.0)
        .build();
    assert_eq!(
        outside.effective_stroke_align(),
        Md3ProgressStrokeAlign::Outside
    );
    // Outside-aligned stroke: centreline radius = (size + stroke) / 2 = 22.
    assert!((outside.effective_centreline_radius_dp() - 22.0).abs() < 1e-3);

    // The 2023 explicit padding still applies (Flutter `padding` is not
    // year-gated, `progress_indicator.dart:1006-1011,1159-1160`).
    let padded2023 = Md3ProgressIndicator::circular()
        .with_circular_track_padding(2.0)
        .build();
    assert!((padded2023.effective_circular_track_padding_dp() - 2.0).abs() < 1e-3);

    // Invalid explicit values fall back to the year-aware defaults.
    let repaired = Md3ProgressIndicator::circular()
        .year2023(false)
        .with_size(0.0)
        .with_circular_track_padding(f32::NAN)
        .build();
    assert!((repaired.effective_size_dp() - 40.0).abs() < 1e-3);
    assert!((repaired.effective_circular_track_padding_dp() - 4.0).abs() < 1e-3);
}

/// WP-17 (M23/F14): a post-2023 determinate ring spawns 48 dp wide
/// (40 dp box + 4 dp padding each side, `progress_indicator.dart:1599-1608`),
/// paints its primary arc on the 18 dp inside centreline inside the padded
/// box, and paints the inactive `secondaryContainer` track past the value.
#[test]
fn circular_progress_post2023_padded_ring_with_track() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .year2023(false)
            .spawn(commands, parent, active_theme)
    });
    let layout = node(&app, entity);
    assert_px(layout.min_width, 48.0);
    assert_px(layout.min_height, 48.0);
    assert_px(layout.padding.left, 4.0);
    assert_px(layout.padding.top, 4.0);
    assert_eq!(layout.border_radius, BorderRadius::all(Val::Px(24.0)));

    // The arc layer centres on the padded box centre (4 + 40 / 2 = 24) and
    // paints the 18 dp inside centreline; the track layer paints behind it.
    let paints = arc_paints(&app, entity);
    assert_eq!(paints.len(), 2, "track layer plus arc layer");
    let arc = &paints[1];
    assert_eq!(arc.token, SemanticToken::Primary);
    assert!(
        (arc.radius_dp - 18.0).abs() < 1e-3,
        "arc centreline radius {}",
        arc.radius_dp
    );
    assert_eq!(paints[0].token, SemanticToken::SecondaryContainer);
    let arc_node = children_of(&app, entity)
        .into_iter()
        .find(|child| {
            app.world()
                .get::<bevy_ui_material::Md3CircularArcPaint>(*child)
                .is_some_and(|p| p == arc)
        })
        .expect("arc layer node");
    let arc_layout = node(&app, arc_node);
    let centre_x = match (arc_layout.left, arc_layout.width) {
        (Val::Px(left), Val::Px(width)) => left + width * 0.5,
        other => panic!("arc left/width are not pixels: {other:?}"),
    };
    let centre_y = match (arc_layout.top, arc_layout.height) {
        (Val::Px(top), Val::Px(height)) => top + height * 0.5,
        other => panic!("arc top/height are not pixels: {other:?}"),
    };
    assert!(
        (centre_x - 24.0).abs() < 1e-3,
        "arc layer centre x {centre_x}"
    );
    assert!(
        (centre_y - 24.0).abs() < 1e-3,
        "arc layer centre y {centre_y}"
    );
}

/// WP-17 (F15): the determinate linear track gap ramps linearly over the
/// first 1 % of the value (`progress_indicator.dart:30,256-260`); only the
/// post-2023 style paints a gap at all.
#[test]
fn linear_track_gap_ramps_over_first_percent() {
    let post = Md3ProgressIndicator::linear().year2023(false).build();
    assert!((post.effective_track_gap_dp_at(0.0)).abs() < 1e-3);
    assert!((post.effective_track_gap_dp_at(0.005) - 2.0).abs() < 1e-3);
    assert!((post.effective_track_gap_dp_at(0.01) - 4.0).abs() < 1e-3);
    assert!((post.effective_track_gap_dp_at(0.5) - 4.0).abs() < 1e-3);
    assert!((post.effective_track_gap_fraction(0.5, 200.0) - 0.02).abs() < 1e-3);
    assert!((post.linear_track_start_fraction(0.5, 200.0) - 0.52).abs() < 1e-3);
    assert!((post.effective_track_gap_fraction(0.005, 200.0) - 0.01).abs() < 1e-3);
    assert!(
        (post.effective_track_gap_fraction(0.5, 0.0)).abs() < 1e-3,
        "unknown width falls back to no gap fraction"
    );

    let y2023 = Md3ProgressIndicator::linear().build();
    assert!((y2023.effective_track_gap_dp_at(0.5)).abs() < 1e-3);
    assert!((y2023.linear_track_start_fraction(0.5, 200.0) - 0.5).abs() < 1e-3);
}

/// WP-17 (F15): a post-2023 determinate linear indicator spawns a
/// transparent container whose single track segment follows runtime value
/// changes through the fill painter.
#[test]
fn linear_progress_post2023_track_segment_follows_value() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.25)
            .year2023(false)
            .spawn(commands, parent, active_theme)
    });
    assert_eq!(
        background_token(&app, entity),
        None,
        "gapped container paints no track background itself"
    );
    assert_eq!(
        node(&app, entity).border_radius,
        BorderRadius::all(Val::Px(2.0)),
        "post-2023 linear radius is 2 dp"
    );
    let segment = children_of(&app, entity)
        .into_iter()
        .find(|child| background_token(&app, *child) == Some(SemanticToken::SecondaryContainer))
        .expect("track segment");
    assert_eq!(node(&app, segment).left, Val::Percent(25.0));
    assert_eq!(node(&app, segment).margin.left, Val::Px(4.0));

    app.world_mut()
        .get_mut::<Md3ProgressState>(entity)
        .expect("progress state")
        .set_value(0.5);
    app.update();
    assert_eq!(node(&app, segment).left, Val::Percent(50.0));
    assert_eq!(node(&app, segment).margin.left, Val::Px(4.0));
    // The ramp: below 1 % the gap shrinks proportionally (0.5 % -> 2 dp).
    app.world_mut()
        .get_mut::<Md3ProgressState>(entity)
        .expect("progress state")
        .set_value(0.005);
    app.update();
    assert_eq!(node(&app, segment).left, Val::Percent(0.5));
    assert_eq!(node(&app, segment).margin.left, Val::Px(2.0));
}

/// WP-17 (F15): a post-2023 indeterminate linear indicator owns three
/// gapped track segments flanking its two bars; the 2023 style keeps the
/// plain full-width track background.
#[test]
fn linear_progress_post2023_indeterminate_spawns_three_track_segments() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::linear()
            .indeterminate()
            .year2023(false)
            .spawn(commands, parent, active_theme)
    });
    let segments = children_of(&app, entity)
        .into_iter()
        .filter(|child| background_token(&app, *child) == Some(SemanticToken::SecondaryContainer))
        .count();
    assert_eq!(segments, 3, "three indeterminate track segments");

    let plain_entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::linear()
            .indeterminate()
            .spawn(commands, parent, active_theme)
    });
    assert_eq!(
        background_token(&app, plain_entity),
        Some(SemanticToken::SecondaryContainer),
        "2023 style keeps the full-width track background"
    );
}

/// WP-17 (F16): indeterminate indicators publish the loading-spinner role
/// with a label but no numeric range; determinate indicators publish the
/// progress-bar role with the 0–100 range; runtime mode switches follow
/// (`progress_indicator.dart:146-161`).
#[test]
fn progress_indeterminate_publishes_loading_spinner_semantics() {
    let mut app = test_app_with_communication();
    let linear = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::linear()
            .indeterminate()
            .with_semantics_label("Loading")
            .spawn(commands, parent, active_theme)
    });
    let meta = a11y_meta(&app, linear);
    assert_eq!(meta.role, Md3A11yRole::LoadingSpinner);
    assert_eq!(meta.label.as_deref(), Some("Loading"));
    assert_eq!(meta.numeric_value, None);
    assert_eq!(meta.numeric_min, None);
    assert_eq!(meta.numeric_max, None);

    app.world_mut()
        .get_mut::<Md3ProgressState>(linear)
        .expect("progress state")
        .set_value(0.4);
    app.update();
    let meta = a11y_meta(&app, linear);
    assert_eq!(meta.role, Md3A11yRole::ProgressBar);
    assert_eq!(meta.numeric_value, Some(40.0));

    app.world_mut()
        .get_mut::<Md3ProgressState>(linear)
        .expect("progress state")
        .set_indeterminate();
    app.update();
    let meta = a11y_meta(&app, linear);
    assert_eq!(meta.role, Md3A11yRole::LoadingSpinner);
    assert_eq!(meta.numeric_value, None);
    assert_eq!(meta.numeric_min, None);
    assert_eq!(meta.numeric_max, None);

    // Circular rings follow the same wrapper through the ring painter.
    let circular = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3ProgressIndicator::circular()
            .indeterminate()
            .spawn(commands, parent, active_theme)
    });
    assert_eq!(a11y_meta(&app, circular).role, Md3A11yRole::LoadingSpinner);
    app.world_mut()
        .get_mut::<Md3ProgressState>(circular)
        .expect("progress state")
        .set_value(0.25);
    app.update();
    let meta = a11y_meta(&app, circular);
    assert_eq!(meta.role, Md3A11yRole::ProgressBar);
    assert_eq!(meta.numeric_value, Some(25.0));
    assert_eq!(meta.numeric_max, Some(100.0));
}

/// WP-17 (FE-RefreshProgressIndicator, FALSE-POSITIVE acceptance): the
/// refresh surface carries Flutter's 2 dp elevation (quantized to the
/// crate's `Level2`, `progress_indicator.dart:1320`) and the
/// loading-spinner semantics wrapper with its label
/// (`progress_indicator.dart:146-161`).
#[test]
fn refresh_indicator_elevation_and_semantics_acceptance() {
    let mut app = test_app_with_communication();
    let entity = spawn_widget_frame(&mut app, |commands, parent, active_theme| {
        Md3RefreshIndicator::new()
            .with_semantics_label("Refreshing")
            .spawn(commands, parent, active_theme)
    });
    assert_eq!(elevation_level(&app, entity), ElevationLevel::Level2);
    let meta = a11y_meta(&app, entity);
    assert_eq!(meta.role, Md3A11yRole::LoadingSpinner);
    assert_eq!(meta.label.as_deref(), Some("Refreshing"));
    assert_eq!(meta.numeric_value, None);
    assert_eq!(meta.numeric_min, None);
    assert_eq!(meta.numeric_max, None);
}

/// False-positive audit (`MD3-COMM-07`): Flutter's `_RenderBadge` applies
/// the `(0, 8)` offset compensation and then places the label with
/// `alignment.alongOffset(Offset(width - widthOffset, height)) - (0, badgeSize / 2)`
/// (`badge.dart:200-245`). With the default directional offset `(4, -4)` this
/// yields `top = -4` on top corners and `bottom = -12` on bottom corners; the
/// bottom inset is not the mirrored top value. The crate matches Flutter, so
/// the reported "asymmetric bottom corner" is a false positive (the doc
/// sentence claiming a mirror is what needs correcting).
#[test]
fn badge_bottom_offsets_match_flutter_render_badge_not_mirrored_top() {
    let mut app = test_app_with_communication();
    let large_top = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3Badge::large("3")
            .alignment(Md3BadgeAlignment::TopEnd)
            .spawn(commands, parent, theme)
    });
    let large_bottom = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3Badge::large("3")
            .alignment(Md3BadgeAlignment::BottomEnd)
            .spawn(commands, parent, theme)
    });
    let small_bottom = spawn_widget_frame(&mut app, |commands, parent, theme| {
        Md3Badge::small()
            .alignment(Md3BadgeAlignment::BottomStart)
            .spawn(commands, parent, theme)
    });

    // Top-end large badge: offset.y (-4) + compensation (8) - half height (8) = -4.
    assert_eq!(node(&app, large_top).top, Val::Px(-4.0));
    assert_eq!(node(&app, large_top).bottom, Val::Auto);
    // Bottom-end large badge: top = parent_height - 4, so the 16 dp badge
    // overhangs the bottom edge by 12 dp => Bevy bottom inset -12.
    assert_eq!(node(&app, large_bottom).bottom, Val::Px(-12.0));
    assert_eq!(node(&app, large_bottom).top, Val::Auto);
    // Small dots ignore the offset; a bottom-aligned 6 dp dot sits fully
    // below the parent edge (bottom inset -6), matching Flutter's
    // zero-offset alignment placement.
    assert_eq!(node(&app, small_bottom).bottom, Val::Px(-6.0));
}
