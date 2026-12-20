use super::common::{
    assert_close, current_theme, progress_state, pump, px, spawn_widget, test_app_with_raised_clamp,
};

use super::{EPS, visible_arc_ticks};

use bevy::ecs::hierarchy::Children;

use bevy::prelude::{BackgroundColor, Node, Val};

use bevy::ui::{BorderColor, UiRect};

use bevy_ui_material::components::communication::indicators::{
    CIRCULAR_INDETERMINATE_DURATION_SECS, CIRCULAR_INDETERMINATE_ROTATION_SECS,
    CIRCULAR_PROGRESS_SIZE_DP, CIRCULAR_PROGRESS_STROKE_DP,
};

use bevy_ui_material::components::communication::{
    FOUR_COLOR_TOKENS, INDETERMINATE_DURATION_SECS, Md3ProgressIndicator, Md3ProgressState,
    fast_out_slow_in,
};

use bevy_ui_material::{Md3Theme, SemanticToken};

#[test]
fn circular_progress_arc_reflects_value() {
    // Determinate rings paint one tick per `1 / 48` of the sweep
    // (`src/components/communication/indicators.rs`, `Md3ProgressArcTick`).
    // The previous quarter-border approximation turned a 50 % ring into a
    // three-quarter arc (`circular_arc_border`); that approximation is now
    // reserved for the indeterminate ring.
    let cases: [(f32, usize); 3] = [(0.25, 12), (0.5, 24), (1.0, 48)];
    for (value, expected_ticks) in cases {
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
        assert_eq!(
            visible_arc_ticks(&app, ring),
            expected_ticks,
            "painted ticks for value {value}"
        );
        let scheme = current_theme(&app).color_scheme();
        for child in app.world().get::<Children>(ring).into_iter().flatten() {
            assert_eq!(
                app.world().get::<BackgroundColor>(*child),
                Some(&BackgroundColor(scheme.primary)),
                "every arc tick paints the primary role"
            );
        }
    }

    // The indeterminate ring paints Flutter's moving head/tail arc with ticks;
    // the rounded border quarters stay empty so the arc is not doubled.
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
        visible_arc_ticks(&app, ring) >= 1,
        "the collapsed sweep still paints Flutter's square-cap dot at phase zero"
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
        "the ring border stays clear while the ticks animate"
    );
    let grown = visible_arc_ticks(&app, ring);
    assert!(
        grown >= 30,
        "the arc grows to the three-quarter span at mid-cycle, saw {grown} ticks"
    );

    // The tail then catches up over the second half, shrinking the arc again.
    pump(&mut app, CIRCULAR_INDETERMINATE_DURATION_SECS * 0.25);
    let shrunk = visible_arc_ticks(&app, ring);
    assert!(
        shrunk < grown,
        "the tail shrinks the arc after the midpoint: {shrunk} < {grown}"
    );

    // A determinate value change repaints the arc through the sync system: a
    // 25 % ring grows to 50 % (12 -> 24 ticks) instead of jumping to 75 %.
    let mut app = test_app_with_raised_clamp();
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.25)
            .spawn(commands, parent, theme)
    });
    assert_eq!(visible_arc_ticks(&app, ring), 12);
    app.world_mut()
        .entity_mut(ring)
        .get_mut::<Md3ProgressState>()
        .expect("progress state")
        .set_value(0.5);
    pump(&mut app, 0.0);
    assert_eq!(
        visible_arc_ticks(&app, ring),
        24,
        "the arc follows a runtime value change"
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
        visible_arc_ticks(&app, ring) >= 1,
        "the collapsed arc keeps its square-cap dot instead of vanishing"
    );

    let quarter = CIRCULAR_INDETERMINATE_DURATION_SECS * 0.25;
    pump(&mut app, quarter);
    let state = progress_state(&app, ring);
    assert_close(state.circular_phase, 0.25, EPS, "quarter circular cycle");
    let (start_quarter, sweep_quarter) = state.circular_indeterminate_arc();
    let quarter_ticks = visible_arc_ticks(&app, ring);
    assert!(
        quarter_ticks > 0,
        "the head sweep grows the arc after a quarter cycle"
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
    let half_ticks = visible_arc_ticks(&app, ring);
    assert!(
        half_ticks > quarter_ticks,
        "the arc keeps growing until the midpoint: {half_ticks} > {quarter_ticks}"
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
        visible_arc_ticks(&app, ring) < half_ticks,
        "fewer ticks are painted while the tail catches up"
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
    // i.e. 40 of the 48 tick centres; `advance` pins the circular phase and
    // rotation to zero under Reduced Motion.
    pump(&mut app, 0.5);
    let state = progress_state(&app, ring);
    assert_close(state.circular_phase, 0.0, EPS, "frozen circular phase");
    assert_close(state.circular_rotation, 0.0, EPS, "frozen rotation");
    let reference = visible_arc_ticks(&app, ring);
    assert_eq!(
        reference, 40,
        "the static reference arc spans the gallery's 298° frozen sweep"
    );

    pump(&mut app, 2.0);
    assert_eq!(
        visible_arc_ticks(&app, ring),
        reference,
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

// ---------------------------------------------------------------------------
// Banner
// ---------------------------------------------------------------------------
