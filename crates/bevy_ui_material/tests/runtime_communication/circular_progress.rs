use super::common::{
    assert_close, current_theme, progress_state, pump, px, spawn_widget, test_app_with_raised_clamp,
};

use super::{EPS, arc_paints, arc_sweep};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;

use bevy::prelude::{Node, Val};

use bevy::ui::{BorderColor, UiRect};

use bevy_ui_material::components::communication::indicators::{
    CIRCULAR_INDETERMINATE_DURATION_SECS, CIRCULAR_INDETERMINATE_ROTATION_SECS,
    CIRCULAR_PROGRESS_SIZE_DP, CIRCULAR_PROGRESS_STROKE_DP,
};

use bevy_ui_material::components::communication::{
    FOUR_COLOR_TOKENS, INDETERMINATE_DURATION_SECS, Md3ProgressIndicator, Md3ProgressState,
    fast_out_slow_in,
};

use bevy_ui_material::{
    Md3ArcCapMode, Md3ProgressIndicatorThemeData, Md3Theme, SemanticToken, ThemeBackgroundColor,
    ThemeBorderColor, ThemeMode,
};

#[test]
fn circular_progress_arc_reflects_value() {
    // Determinate rings paint one continuous arc layer whose sweep is the
    // exact value fraction (`progress_indicator.dart`,
    // `_CircularProgressIndicatorPainter`); the previous quarter-border
    // approximation turned a 50 % ring into a three-quarter arc.
    let cases: [(f32, f32); 3] = [
        (0.25, std::f32::consts::FRAC_PI_2),
        (0.5, std::f32::consts::PI),
        (1.0, std::f32::consts::TAU),
    ];
    for (value, expected_sweep) in cases {
        let mut app = test_app_with_raised_clamp();
        let ring = spawn_widget(&mut app, move |commands, parent, theme| {
            Md3ProgressIndicator::circular()
                .determinate(value)
                .spawn(commands, parent, theme)
        });
        let node = app.world().entity(ring).get::<Node>().expect("ring node");
        assert_eq!(
            node.border,
            UiRect::all(Val::Px(0.0)),
            "a determinate ring no longer paints quarter borders for value {value}"
        );
        assert_close(px(node.min_width), 36.0, EPS, "circular box min width");
        assert_close(px(node.min_height), 36.0, EPS, "circular box min height");
        assert_eq!(node.width, Val::Auto, "loose width, not a tight 36 dp box");
        assert_eq!(
            node.height,
            Val::Auto,
            "loose height, not a tight 36 dp box"
        );
        let paints = arc_paints(&app, ring);
        assert_eq!(
            paints.len(),
            1,
            "one continuous arc layer for value {value}"
        );
        let paint = &paints[0];
        assert_close(
            paint.sweep_radians,
            expected_sweep,
            EPS,
            "painted sweep for the case value",
        );
        assert_eq!(paint.cap_mode, Md3ArcCapMode::Butt, "2023 determinate cap");
        assert_close(paint.radius_dp, 18.0, EPS, "centreline radius");
        assert_close(paint.stroke_dp, 4.0, EPS, "stroke width");
        assert_eq!(paint.token, SemanticToken::Primary, "arc paints primary");
        assert_eq!(paint.color_override, None);
    }

    // The indeterminate ring paints Flutter's moving head/tail arc as one
    // layer; the rounded border quarters stay empty so the arc is not doubled.
    let mut app = test_app_with_raised_clamp();
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .indeterminate()
            .spawn(commands, parent, theme)
    });
    let border = app.world().entity(ring).get::<Node>().expect("ring").border;
    assert_eq!(
        [
            px(border.top),
            px(border.right),
            px(border.bottom),
            px(border.left)
        ],
        [0.0, 0.0, 0.0, 0.0],
        "the animated arc replaces the quarter-border approximation"
    );
    assert!(
        arc_sweep(&app, ring) > 0.0,
        "the collapsed sweep still paints Flutter's square-cap dot at phase zero"
    );
    assert_eq!(
        arc_paints(&app, ring)[0].cap_mode,
        Md3ArcCapMode::Square,
        "indeterminate 2023 square cap"
    );

    // The head grows over the first half of the 1333 ms cycle, so the painted
    // arc expands; source: `_strokeHeadTween`
    // (`progress_indicator.dart:1060-1065`).
    pump(&mut app, CIRCULAR_INDETERMINATE_DURATION_SECS * 0.5);
    let border = app.world().entity(ring).get::<Node>().expect("ring").border;
    assert_eq!(
        [
            px(border.top),
            px(border.right),
            px(border.bottom),
            px(border.left)
        ],
        [0.0, 0.0, 0.0, 0.0],
        "the ring border stays clear while the layer animates"
    );
    let grown = arc_sweep(&app, ring);
    assert_close(
        grown,
        1.5 * std::f32::consts::PI,
        0.01,
        "the arc grows to the three-quarter span at mid-cycle",
    );

    // The tail then catches up over the second half, shrinking the arc again.
    pump(&mut app, CIRCULAR_INDETERMINATE_DURATION_SECS * 0.25);
    let shrunk = arc_sweep(&app, ring);
    assert!(
        shrunk < grown,
        "the tail shrinks the arc after the midpoint: {shrunk} < {grown}"
    );

    // A determinate value change repaints the arc through the sync system: a
    // 25 % ring grows to 50 % instead of jumping to 75 %.
    let mut app = test_app_with_raised_clamp();
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.25)
            .spawn(commands, parent, theme)
    });
    assert_close(
        arc_sweep(&app, ring),
        std::f32::consts::FRAC_PI_2,
        EPS,
        "quarter sweep at spawn",
    );
    app.world_mut()
        .entity_mut(ring)
        .get_mut::<Md3ProgressState>()
        .expect("progress state")
        .set_value(0.5);
    pump(&mut app, 0.0);
    assert_close(
        arc_sweep(&app, ring),
        std::f32::consts::PI,
        EPS,
        "the arc follows a runtime value change",
    );
}

/// The determinate arc is one continuous shader layer, not segments:
/// a 0.6 ring paints a single quad whose paint starts at the top
/// (start −π/2 from +x) with a 216° sweep and butt caps, so there are no
/// joints to bead or crack. The old pill ticks overshot both caps (ink to
/// −8° before the top and 219° at the end, measured in the parity images).
#[test]
fn circular_arc_is_one_continuous_layer() {
    use std::f32::consts::FRAC_PI_2;

    let mut app = test_app_with_raised_clamp();
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.6)
            .spawn(commands, parent, theme)
    });
    pump(&mut app, 0.0);

    let children: Vec<Entity> = app
        .world()
        .get::<Children>(ring)
        .expect("ring children")
        .iter()
        .copied()
        .collect();
    assert_eq!(children.len(), 1, "one arc layer, 2023 style has no track");

    let paints = arc_paints(&app, ring);
    assert_eq!(paints.len(), 1);
    let paint = &paints[0];
    assert_close(
        paint.start_radians,
        -FRAC_PI_2,
        EPS,
        "arc starts exactly at the top",
    );
    assert_close(
        paint.sweep_radians,
        216.0_f32.to_radians(),
        0.001,
        "arc sweep is the exact 0.6 fraction",
    );
    assert_eq!(paint.cap_mode, Md3ArcCapMode::Butt, "2023 determinate cap");
    assert_close(paint.radius_dp, 18.0, EPS, "centreline radius");
    assert_close(paint.stroke_dp, 4.0, EPS, "stroke width");

    // The layer node covers the widest cap reach around the ring centre
    // (18, 18): box 2 * (18 + 4) = 44 dp centred there.
    let node = app.world().get::<Node>(children[0]).expect("layer node");
    assert_close(px(node.width), 44.0, EPS, "layer box width");
    assert_close(px(node.height), 44.0, EPS, "layer box height");
    assert_close(
        px(node.width).mul_add(0.5, px(node.left)),
        18.0,
        EPS,
        "layer centred on the ring centre x",
    );
    assert_close(
        px(node.height).mul_add(0.5, px(node.top)),
        18.0,
        EPS,
        "layer centred on the ring centre y",
    );

    // A settled determinate ring rewrites nothing per frame: pumping more
    // frames leaves the paint bit-identical.
    let before = *paint;
    pump(&mut app, 0.5);
    assert_eq!(
        arc_paints(&app, ring)[0],
        before,
        "no per-frame writes at rest"
    );
}

#[test]
fn indeterminate_circular_progress_animates_head_tail_and_rotation() {
    let mut app = test_app_with_raised_clamp();
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .indeterminate()
            .spawn(commands, parent, theme)
    });

    // `_strokeHeadTween`/`_strokeTailTween` compose a 1333 ms cycle with the
    // rotation on an independent 2222 ms sawtooth
    // (`progress_indicator.dart:1057-1069`). The arc is collapsed at phase 0,
    // but Flutter's square cap still paints a dot at the arc start.
    let state = progress_state(&app, ring);
    assert_eq!(state.circular_phase, 0.0);
    assert_eq!(state.circular_rotation, 0.0);
    assert!(
        arc_sweep(&app, ring) > 0.0,
        "the collapsed arc keeps its square-cap dot instead of vanishing"
    );

    let quarter = CIRCULAR_INDETERMINATE_DURATION_SECS * 0.25;
    pump(&mut app, quarter);
    let state = progress_state(&app, ring);
    assert_close(state.circular_phase, 0.25, EPS, "quarter circular cycle");
    let (start_quarter, sweep_quarter) = state.circular_indeterminate_arc();
    let quarter_sweep = arc_sweep(&app, ring);
    assert!(
        quarter_sweep > 0.0,
        "the head sweep grows the arc after a quarter cycle"
    );
    assert_close(
        quarter_sweep,
        sweep_quarter,
        0.01,
        "the layer paint follows the head sweep",
    );
    assert!(
        sweep_quarter > 0.0 && sweep_quarter < 1.5 * std::f32::consts::PI,
        "the head is still growing at a quarter cycle"
    );

    // At the midpoint the head reached the full three-quarter span while the
    // tail has not started, matching `Interval(0.0, 0.5)`.
    pump(&mut app, quarter);
    let state = progress_state(&app, ring);
    assert_close(state.circular_phase, 0.5, EPS, "half circular cycle");
    let (start_half, sweep_half) = state.circular_indeterminate_arc();
    assert_close(
        sweep_half,
        1.5 * std::f32::consts::PI,
        EPS,
        "the head sweep reaches three quarters at the midpoint",
    );
    let half_sweep = arc_sweep(&app, ring);
    assert!(
        half_sweep > quarter_sweep,
        "the arc keeps growing until the midpoint: {half_sweep} > {quarter_sweep}"
    );
    assert!(
        (start_half - start_quarter).abs() > 0.01,
        "the independent rotation moves the arc start"
    );

    // The tail catches up over the second half, shrinking the arc again while
    // the rotation keeps advancing.
    pump(&mut app, quarter);
    let state = progress_state(&app, ring);
    assert_close(
        state.circular_phase,
        0.75,
        EPS,
        "three-quarter circular cycle",
    );
    let (_, sweep_three_quarter) = state.circular_indeterminate_arc();
    assert!(
        sweep_three_quarter < sweep_half,
        "the tail shrinks the arc after the midpoint"
    );
    assert!(
        arc_sweep(&app, ring) < half_sweep,
        "the painted sweep shrinks while the tail catches up"
    );
    let elapsed = quarter * 3.0;
    assert_close(
        state.circular_rotation,
        (elapsed / CIRCULAR_INDETERMINATE_ROTATION_SECS).fract(),
        EPS,
        "rotation advances on its own 2222 ms sawtooth",
    );
}

#[test]
fn reduced_motion_shows_static_circular_reference_arc() {
    let mut app = test_app_with_raised_clamp();
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .indeterminate()
            .spawn(commands, parent, theme)
    });

    // The still reference is the Flutter gallery's frozen snapshot: a 298°
    // sweep starting 301° clockwise from the top (gap centred on the left),
    // painted with Flutter's indeterminate square caps (the shader extends
    // half the stroke past each end, `progress_indicator.dart:754-757`);
    // `advance` pins the circular phase and rotation to zero under Reduced
    // Motion.
    pump(&mut app, 0.5);
    let state = progress_state(&app, ring);
    assert_close(state.circular_phase, 0.0, EPS, "frozen circular phase");
    assert_close(state.circular_rotation, 0.0, EPS, "frozen rotation");
    let paint = arc_paints(&app, ring)[0];
    let start_from_top =
        (paint.start_radians + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU);
    assert_close(
        start_from_top,
        301.0_f32.to_radians(),
        0.001,
        "the static reference arc starts at 301° from the top",
    );
    assert_close(
        paint.sweep_radians,
        298.0_f32.to_radians(),
        0.001,
        "the static reference arc spans the gallery's 298° frozen sweep",
    );
    assert_eq!(paint.cap_mode, Md3ArcCapMode::Square);

    pump(&mut app, 2.0);
    assert_eq!(
        arc_paints(&app, ring)[0],
        paint,
        "the reference arc does not animate under Reduced Motion"
    );
}

/// Pins the pure Flutter painter/port constants: the `36 × 4 dp` ring
/// geometry, the `1333 ms` head/tail cycle with its independent `2222 ms`
/// rotation (`progress_indicator.dart:26,1057-1069`), and the
/// `(start, sweep)` pairs of sampled cycle positions from
/// `_CircularProgressIndicatorPainter` (`progress_indicator.dart:679-687`:
/// `arcStart = tail * 3/2π + rotation * 2π + offset * π/2`,
/// `arcSweep = max((head - tail) * 3/2π, 0.001)`), expressed clockwise from
/// the top like the tick layout. `fastOutSlowIn(0.5) ≈ 0.7754` for
/// `Cubic(0.4, 0.0, 0.2, 1.0)`.
#[test]
fn circular_indeterminate_arc_matches_flutter_painter() {
    use std::f32::consts::PI;

    assert_close(CIRCULAR_PROGRESS_SIZE_DP, 36.0, EPS, "circular ring size");
    assert_close(
        CIRCULAR_PROGRESS_STROKE_DP,
        4.0,
        EPS,
        "circular ring stroke",
    );
    assert_close(
        CIRCULAR_INDETERMINATE_DURATION_SECS,
        1.333,
        EPS,
        "head/tail cycle",
    );
    assert_close(
        CIRCULAR_INDETERMINATE_ROTATION_SECS,
        2.222,
        EPS,
        "rotation cycle",
    );
    assert_close(
        fast_out_slow_in(0.5),
        0.7754,
        0.001,
        "fastOutSlowIn midpoint",
    );

    let mut state = Md3ProgressIndicator::circular().indeterminate().build();
    let mut arc_at = |phase: f32, rotation: f32| {
        state.circular_phase = phase;
        state.circular_rotation = rotation;
        state.circular_indeterminate_arc()
    };

    // t = 0: collapsed arc at the top, Flutter's epsilon sweep.
    let (start, sweep) = arc_at(0.0, 0.0);
    assert_close(start, 0.0, EPS, "start at t=0");
    assert_close(sweep, 0.001, EPS, "epsilon sweep at t=0");

    // t = 333.25 ms: head halfway eased, tail still at zero;
    // start = 0.15 * 2π + 0.25 * π/2 = 76.5°.
    let (start, sweep) = arc_at(0.25, 0.15);
    assert_close(
        start,
        76.5_f32.to_radians(),
        0.002,
        "start at quarter cycle",
    );
    assert_close(
        sweep,
        0.7754 * 1.5 * PI,
        0.002,
        "growing sweep at quarter cycle",
    );

    // t = 666.5 ms: head complete, tail not started; the full
    // three-quarter sweep. start = 0.3 * 2π + 0.5 * π/2 = 153°.
    let (start, sweep) = arc_at(0.5, 0.3);
    assert_close(start, 153.0_f32.to_radians(), 0.002, "start at half cycle");
    assert_close(sweep, 1.5 * PI, 0.002, "full sweep at half cycle");

    // t = 999.75 ms: tail halfway eased, shrinking the arc;
    // start = 0.7754 * 3/2π + 0.45 * 2π + 0.75 * π/2 ≈ 78.9°,
    // sweep = (1 - 0.7754) * 3/2π.
    let (start, sweep) = arc_at(0.75, 0.45);
    assert_close(
        start,
        78.9_f32.to_radians(),
        0.01,
        "start at three-quarter cycle",
    );
    assert_close(
        sweep,
        (1.0 - 0.7754) * 1.5 * PI,
        0.002,
        "shrinking sweep at three-quarter cycle",
    );

    // End of the 1333 ms cycle: head and tail both complete, the arc
    // collapses again; start = 3/2π + π (rotation 0.5) + π/2 ≡ π.
    let (start, sweep) = arc_at(1.0, 0.5);
    assert_close(start, PI, 0.002, "start at cycle end");
    assert_close(sweep, 0.001, EPS, "epsilon sweep at cycle end");
}

#[test]
fn indeterminate_circular_progress_cycles_four_colors() {
    let mut app = test_app_with_raised_clamp();
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .indeterminate()
            .four_color()
            .spawn(commands, parent, theme)
    });

    // The cycle walks `primary → primary-container → tertiary →
    // tertiary-container`, one step per quarter of the 1.8 s indeterminate
    // cycle.
    pump(&mut app, 0.0);
    let scheme = current_theme(&app).color_scheme();
    let state = progress_state(&app, ring);
    assert!(state.four_color_active());
    assert_eq!(state.four_color_index(), Some(0));
    assert_eq!(state.indicator_paint_token(), FOUR_COLOR_TOKENS[0]);
    assert_eq!(
        app.world().entity(ring).get::<BorderColor>(),
        Some(&BorderColor::all(scheme.primary))
    );

    pump(&mut app, INDETERMINATE_DURATION_SECS / 4.0);
    let state = progress_state(&app, ring);
    assert_eq!(state.four_color_index(), Some(1));
    assert_eq!(
        app.world().entity(ring).get::<BorderColor>(),
        Some(&BorderColor::all(scheme.primary_container)),
        "quarter cycle paints the primary container"
    );

    pump(&mut app, INDETERMINATE_DURATION_SECS / 4.0);
    assert_eq!(progress_state(&app, ring).four_color_index(), Some(2));
    assert_eq!(
        app.world().entity(ring).get::<BorderColor>(),
        Some(&BorderColor::all(scheme.tertiary)),
        "half cycle paints the tertiary role"
    );

    pump(&mut app, INDETERMINATE_DURATION_SECS / 4.0);
    assert_eq!(progress_state(&app, ring).four_color_index(), Some(3));
    assert_eq!(
        app.world().entity(ring).get::<BorderColor>(),
        Some(&BorderColor::all(scheme.tertiary_container)),
        "three-quarter cycle paints the tertiary container"
    );

    pump(&mut app, INDETERMINATE_DURATION_SECS / 4.0);
    let state = progress_state(&app, ring);
    assert_eq!(state.four_color_index(), Some(0), "the cycle wraps");
    assert_eq!(
        app.world().entity(ring).get::<BorderColor>(),
        Some(&BorderColor::all(scheme.primary)),
        "the wrapped cycle returns to primary"
    );

    // The flag is a no-op for a linear, determinate, or wavy indicator.
    let linear = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .indeterminate()
            .four_color()
            .spawn(commands, parent, theme)
    });
    let determinate = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .four_color()
            .spawn(commands, parent, theme)
    });
    let wavy = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .indeterminate()
            .wavy()
            .four_color()
            .spawn(commands, parent, theme)
    });
    for entity in [linear, determinate, wavy] {
        let state = progress_state(&app, entity);
        assert!(
            !state.four_color_active(),
            "the cycle only applies to circular, indeterminate, flat indicators"
        );
        assert_eq!(state.indicator_paint_token(), SemanticToken::Primary);
    }

    // An explicit colour wins over both the cycle and the semantic role.
    let custom = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .indeterminate()
            .four_color()
            .with_color(scheme.error)
            .spawn(commands, parent, theme)
    });
    pump(&mut app, 0.0);
    let state = progress_state(&app, custom);
    assert_eq!(state.indicator_paint_color(&scheme), scheme.error);
    assert_eq!(
        app.world().entity(custom).get::<BorderColor>(),
        Some(&BorderColor::all(scheme.error))
    );
}

/// The circular track layer must carry the theme track token, not
/// a hard-coded `SecondaryContainer`: several frames, a runtime value
/// change, and a brightness flip keep the configured colour. The 2023
/// style paints the track only when a track colour is configured (theme
/// role here), matching Flutter's `circularTrackColor` resolution.
#[test]
fn circular_track_theme_color_survives_theme_sync_and_brightness_change() {
    let theme_data = Md3ProgressIndicatorThemeData {
        color: Some(SemanticToken::Error),
        track_color: Some(SemanticToken::Tertiary),
        stop_color: Some(SemanticToken::Secondary),
    };
    let mut app = test_app_with_raised_clamp();
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .year2023(false)
            .with_end_stop()
            .theme_data(theme_data.clone())
            .spawn(commands, parent, theme)
    });
    let ring_2023 = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .theme_data(theme_data)
            .spawn(commands, parent, theme)
    });
    let default_ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .year2023(false)
            .without_end_stop()
            .spawn(commands, parent, theme)
    });

    let assert_ring = |app: &App, ring: Entity, with_stop: bool| {
        // Spawn order: track layer first, then the primary arc layer, then
        // the optional stop dot (still a themed background node).
        let paints = arc_paints(app, ring);
        assert_eq!(paints.len(), 2, "one track layer and one arc layer");
        assert_eq!(
            paints[0].token,
            SemanticToken::Tertiary,
            "track layer keeps the theme track token"
        );
        assert_eq!(
            paints[1].token,
            SemanticToken::Error,
            "arc layer keeps the theme active token"
        );
        assert_eq!(
            paints[0].color_override, None,
            "track colour resolves through the token (theme sync safe)"
        );
        assert_eq!(paints[1].color_override, None);
        let stop = app
            .world()
            .get::<Children>(ring)
            .into_iter()
            .flatten()
            .filter(|child| {
                app.world()
                    .get::<ThemeBackgroundColor>(**child)
                    .is_some_and(|t| t.0 == SemanticToken::Secondary)
            })
            .count();
        assert_eq!(stop, usize::from(with_stop));
    };

    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    assert_ring(&app, ring, true);
    assert_ring(&app, ring_2023, false);
    // Default post-2023 ring: track stays SecondaryContainer, arc Primary.
    {
        let paints = arc_paints(&app, default_ring);
        assert_eq!(paints.len(), 2, "default ring owns track + arc layers");
        assert_eq!(paints[0].token, SemanticToken::SecondaryContainer);
        assert_eq!(paints[1].token, SemanticToken::Primary);
    }

    app.world_mut()
        .get_mut::<Md3ProgressState>(ring)
        .expect("progress state")
        .set_value(0.25);
    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    assert_ring(&app, ring, true);

    app.world_mut().resource_mut::<Md3Theme>().mode = ThemeMode::Dark;
    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    assert_ring(&app, ring, true);
    assert_ring(&app, ring_2023, false);
}

/// Clearing a colour override gives an indeterminate ring back the role of
/// its indicator theme.
#[test]
fn indeterminate_ring_restores_the_indicator_theme_binding() {
    let mut app = test_app_with_raised_clamp();
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .indeterminate()
            .theme_data(Md3ProgressIndicatorThemeData {
                color: Some(SemanticToken::Error),
                ..Default::default()
            })
            .spawn(commands, parent, theme)
    });
    let binding = |app: &App| {
        app.world()
            .get::<ThemeBorderColor>(ring)
            .map(|token| token.0)
    };
    let set_override = |app: &mut App, color| {
        app.world_mut()
            .get_mut::<Md3ProgressState>(ring)
            .expect("progress state")
            .color_override = color;
        pump(app, 0.1);
        pump(app, 0.1);
    };
    pump(&mut app, 0.1);
    assert_eq!(binding(&app), Some(SemanticToken::Error));
    set_override(&mut app, Some(bevy::color::Color::WHITE));
    assert_eq!(binding(&app), None, "the override owns the colour");
    set_override(&mut app, None);
    assert_eq!(binding(&app), Some(SemanticToken::Error));
}

// ---------------------------------------------------------------------------
// Banner
// ---------------------------------------------------------------------------
