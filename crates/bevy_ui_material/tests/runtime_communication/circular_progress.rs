use super::common::{
    assert_close, current_theme, progress_state, pump, px, spawn_widget, test_app_with_raised_clamp,
};

use super::{EPS, visible_arc_ticks};

use bevy::app::App;
use bevy::ecs::entity::Entity;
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

use bevy_ui_material::{
    Md3ProgressIndicatorThemeData, Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeBorderColor,
    ThemeMode,
};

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

/// The determinate arc is one continuous stroke, not pill ticks: square
/// segments centred on their cells, with the boundary ticks trimmed to the
/// exact painted interval. At the 36dp default (centreline radius 18dp,
/// stroke 4dp) a 0.6 ring ends at 216° — inside tick 28's cell [210°, 217.5°]
/// — so tick 28 paints only [210°, 216°] centred on 213°, and tick 0 starts
/// at the top instead of straddling it. The old pill ticks (5dp wide,
/// corner radius 2.5dp, centred on cell starts) overshot both caps (ink to
/// −8° before the top and 219° at the end, measured in the parity images)
/// and beaded along the outer edge where the pill ends bulged.
#[test]
fn circular_arc_ticks_are_square_and_trimmed_to_the_value_interval() {
    use std::f32::consts::PI;

    use bevy::prelude::Visibility;
    use bevy::ui::{BorderRadius, UiTransform};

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
    assert_eq!(
        children.len(),
        48,
        "one tick per cell, 2023 style has no track"
    );

    let tick = |app: &App, index: usize| {
        let entity = children[index];
        let node = app.world().get::<Node>(entity).expect("tick node");
        let transform = app
            .world()
            .get::<UiTransform>(entity)
            .expect("tick transform");
        let visibility = *app
            .world()
            .get::<Visibility>(entity)
            .expect("tick visibility");
        (
            px(node.width),
            transform.rotation.as_radians(),
            node.border_radius,
            visibility,
        )
    };

    // Tick 0: full cell [0°, 7.5°] centred on 3.75°, square corners.
    let (_width, rotation, radius, visibility) = tick(&app, 0);
    assert_eq!(visibility, Visibility::Inherited);
    assert_close(
        rotation,
        3.75_f32.to_radians(),
        0.001,
        "first tick is centred on its cell, starting exactly at the top",
    );
    assert_eq!(
        radius,
        BorderRadius::all(Val::Px(0.0)),
        "square ticks merge into one stroke instead of beading"
    );

    // Tick 28: trimmed to [210°, 216°], centred on 213° with the width the
    // span derives at the outer radius: 2 * (18 + 2) * tan(3°) * 1.05.
    let (width, rotation, _radius, visibility) = tick(&app, 28);
    assert_eq!(visibility, Visibility::Inherited);
    // `Rot2::as_radians` normalises to [-π, π], so 213° reads as −147°.
    assert_close(
        rotation,
        2.0f32.mul_add(-PI, 213.0_f32.to_radians()),
        0.001,
        "end tick centre is the middle of the trimmed span",
    );
    let expected_width = 2.0 * 20.0 * 3.0_f32.to_radians().tan() * 1.05;
    assert_close(
        width,
        expected_width,
        0.05,
        "end tick width derives from its 6° span, not a fixed pill width",
    );

    // Ticks past the value stay hidden; the visible count is the ceiling of
    // the painted cells (the end tick is partial, not dropped).
    let (_width, _rotation, _radius, visibility) = tick(&app, 29);
    assert_eq!(visibility, Visibility::Hidden);
    assert_eq!(visible_arc_ticks(&app, ring), 29);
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
    // extended by Flutter's indeterminate square caps (half the 4dp stroke
    // along the path at each end, `progress_indicator.dart:754-757`), so the
    // painted interval is [301° − 6.4°, 301° + 298° + 6.4°] crossing 42 of
    // the 48 tick cells; `advance` pins the circular phase and rotation to
    // zero under Reduced Motion.
    pump(&mut app, 0.5);
    let state = progress_state(&app, ring);
    assert_close(state.circular_phase, 0.0, EPS, "frozen circular phase");
    assert_close(state.circular_rotation, 0.0, EPS, "frozen rotation");
    let reference = visible_arc_ticks(&app, ring);
    assert_eq!(
        reference, 42,
        "the static reference arc spans the gallery's 298° frozen sweep plus square caps"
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

/// Circular track ticks must bind the theme track token, not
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
        let scheme = current_theme(app).color_scheme();
        let world = app.world();
        let children: Vec<Entity> = world
            .get::<Children>(ring)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        let mut track = 0usize;
        let mut arc = 0usize;
        let mut stop = 0usize;
        for child in &children {
            let token = world
                .get::<ThemeBackgroundColor>(*child)
                .map(|t| t.0)
                .expect("circular tick carries a theme binding");
            assert_eq!(
                world.get::<BackgroundColor>(*child).map(|c| c.0),
                Some(scheme.color(token)),
                "tick paints its bound token colour"
            );
            match token {
                SemanticToken::Tertiary => track += 1,
                SemanticToken::Error => arc += 1,
                SemanticToken::Secondary => stop += 1,
                other => panic!("unexpected circular token {other:?}"),
            }
        }
        assert_eq!(track, 48, "every track tick keeps the theme track token");
        assert_eq!(arc, 48, "every arc tick keeps the theme active token");
        assert_eq!(stop, usize::from(with_stop));
    };

    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    assert_ring(&app, ring, true);
    assert_ring(&app, ring_2023, false);
    // Default post-2023 ring: track stays SecondaryContainer, arc Primary.
    {
        let scheme = current_theme(&app).color_scheme();
        let world = app.world();
        let children: Vec<Entity> = world
            .get::<Children>(default_ring)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        assert_eq!(children.len(), 96, "default ring owns arc + track ticks");
        for child in &children {
            let token = world
                .get::<ThemeBackgroundColor>(*child)
                .map(|t| t.0)
                .expect("default tick token");
            assert_eq!(
                world.get::<BackgroundColor>(*child).map(|c| c.0),
                Some(scheme.color(token))
            );
            assert!(
                matches!(
                    token,
                    SemanticToken::Primary | SemanticToken::SecondaryContainer
                ),
                "default ring token {token:?}"
            );
        }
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
