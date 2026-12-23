use super::common::{
    assert_close, current_theme, progress_state, pump, px, spawn_widget, test_app_with_raised_clamp,
};

use super::{EPS, active_wave_dot_count, wave_head_dot_geometry};

use bevy::app::App;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};

use bevy::prelude::{BackgroundColor, Node, Val};

use bevy_ui_material::components::communication::indicators::{
    CIRCULAR_PROGRESS_SIZE_DP, Md3ProgressCircularWaveDot, Md3ProgressWaveDot,
    circular_wave_radius_dp, linear_wave_y_dp, spawn_linear_wave_dots,
};

use bevy_ui_material::components::communication::{
    Md3ProgressIndicator, Md3ProgressState, WAVE_DURATION_SECS, WAVE_HEAD_DOT_DIAMETER_DP,
    WAVE_INDETERMINATE_FILL_DURATION_SECS,
};

use bevy_ui_material::{
    Md3ProgressIndicatorThemeData, Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeMode,
};

/// `.wavy()` must actually render wavy visuals from `spawn()` (both shapes):
/// linear spawns sampled sine dots instead of flat fill bars, circular spawns
/// scalloped dots at varying radii with the stop dot on the wave path, and
/// the indeterminate variants move under the `PostUpdate` painters.
#[test]
fn wavy_progress_spawn_renders_wavy_visuals_for_linear_and_circular() {
    let mut app = test_app_with_raised_clamp();

    // Linear wavy (determinate): sine dots + head dot, no flat percent fill.
    let linear = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.5)
            .wavy()
            .with_end_stop()
            .spawn(commands, parent, theme)
    });
    {
        let world = app.world_mut();
        let mut query = world.query::<(&ChildOf, &Md3ProgressWaveDot)>();
        let dots: Vec<_> = query
            .iter(world)
            .filter(|(child, _)| child.0 == linear)
            .map(|(_, dot)| *dot)
            .collect();
        assert_eq!(dots.len(), 46, "45 sampled dots + head dot");
        assert_eq!(dots.iter().filter(|dot| dot.is_head_dot).count(), 1);
    }
    assert_eq!(active_wave_dot_count(&mut app, linear), 23);
    assert_eq!(
        app.world().get::<Children>(linear).map(|c| c.len()),
        Some(46),
        "wavy linear spawns dots + head dot and no flat fill bars"
    );

    // Circular wavy (determinate): 24 scalloped dots + stop dot on the path.
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .wavy()
            .with_end_stop()
            .spawn(commands, parent, theme)
    });
    let wave_dot_centres = |app: &mut App, ring: Entity, stop_only: bool| -> Vec<(f32, f32)> {
        let world = app.world_mut();
        let mut query = world.query::<(&ChildOf, &Md3ProgressCircularWaveDot, &Node)>();
        query
            .iter(world)
            .filter(|(_, dot, _)| dot.is_stop_dot == stop_only)
            .filter(|(child, _, _)| child.0 == ring)
            .map(|(_, dot, node)| {
                (
                    f32::mul_add(dot.dot_dp, 0.5, px(node.left)),
                    f32::mul_add(dot.dot_dp, 0.5, px(node.top)),
                )
            })
            .collect()
    };
    let centres = wave_dot_centres(&mut app, ring, false);
    assert_eq!(centres.len(), 24, "wavy circular dot count");
    let centre = CIRCULAR_PROGRESS_SIZE_DP * 0.5;
    let radii: Vec<f32> = centres
        .iter()
        .map(|(x, y)| (x - centre).hypot(y - centre))
        .collect();
    let radius_spread = radii.iter().copied().fold(f32::MIN, f32::max)
        - radii.iter().copied().fold(f32::MAX, f32::min);
    assert!(
        radius_spread > 1.0,
        "wavy circular radii vary around the ring, spread {radius_spread}"
    );
    let stops = wave_dot_centres(&mut app, ring, true);
    assert_eq!(stops.len(), 1, "determinate wavy circular stop dot");
    let (sx, sy) = stops[0];
    let stop_radius = (sx - centre).hypot(sy - centre);
    // Default track height 4 dp -> amplitude 2 dp; the 2023 centre-aligned
    // stroke paints its centreline at size / 2 = 18 dp, and at value 0.5 the
    // stop sits at the bottom (theta = pi/2) where sin(5 * pi/2) = 1, so
    // r = 18 + 2 (`progress_indicator.dart:719-721` strokeAlign centre).
    let theta = std::f32::consts::TAU.mul_add(0.5, -std::f32::consts::FRAC_PI_2);
    let expected_radius = circular_wave_radius_dp(18.0, 2.0, theta, 0.0);
    assert_close(
        stop_radius,
        expected_radius,
        EPS,
        "stop dot on the wavy path",
    );
    assert_close(expected_radius, 20.0, EPS, "stop radius at the bottom lobe");

    // Indeterminate circular wavy: the scallop travels with the wave phase.
    let spinning = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .indeterminate()
            .wavy()
            .without_end_stop()
            .spawn(commands, parent, theme)
    });
    let before = wave_dot_centres(&mut app, spinning, false);
    pump(&mut app, WAVE_DURATION_SECS * 0.25);
    let after = wave_dot_centres(&mut app, spinning, false);
    assert_eq!(before.len(), after.len());
    let moved = before
        .iter()
        .zip(&after)
        .filter(|((x0, y0), (x1, y1))| (x0 - x1).abs() > 0.25 || (y0 - y1).abs() > 0.25)
        .count();
    assert!(
        moved > 0,
        "indeterminate wavy dots travel with the wave phase"
    );

    // Indeterminate linear wavy: dots spawn from .spawn() and sweep.
    let linear_spinning = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .indeterminate()
            .wavy()
            .without_end_stop()
            .spawn(commands, parent, theme)
    });
    {
        let world = app.world_mut();
        let mut query = world.query::<&ChildOf>();
        let mut count = 0;
        for child in query.iter(world) {
            if child.0 == linear_spinning {
                count += 1;
            }
        }
        assert_eq!(count, 45, "indeterminate wavy linear samples 45 dots");
    }
    pump(&mut app, 0.7);
    assert!(
        active_wave_dot_count(&mut app, linear_spinning) > 5,
        "indeterminate wavy fill sweeps across the sampled dots"
    );
}

/// Spawns a `180 × 24 dp` wavy track carrying `state` and `dot_count` dots.
fn spawn_wavy_track_with_state(
    app: &mut App,
    state: &Md3ProgressState,
    dot_count: usize,
) -> Entity {
    let theme = current_theme(app);
    let parent = app.world_mut().spawn(Node::default()).id();
    let track = {
        let mut commands = app.world_mut().commands();
        let track = commands
            .spawn((
                state.clone(),
                Node {
                    width: Val::Px(180.0),
                    height: Val::Px(24.0),
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();
        spawn_linear_wave_dots(
            &mut commands,
            track,
            &theme,
            state,
            180.0,
            24.0,
            24.0,
            4.0,
            dot_count,
        );
        track
    };
    app.world_mut().flush();
    track
}

/// Spawns a `180 × 24 dp` indeterminate wavy track with five sampled dots and
/// no head dot, for the pure wave-travel pins.
fn spawn_wavy_track(app: &mut App, reduced_motion: bool) -> Entity {
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = reduced_motion;
    let state = Md3ProgressIndicator::linear()
        .indeterminate()
        .wavy()
        .with_track_height(6.0)
        .without_end_stop()
        .build();
    spawn_wavy_track_with_state(app, &state, 5)
}

/// Reads the `Node.top` of the wavy dot nearest to `x_dp`.
fn wave_dot_top(app: &mut App, track: Entity, x_dp: f32) -> f32 {
    let world = app.world_mut();
    let mut query = world.query::<(&ChildOf, &Md3ProgressWaveDot, &Node)>();
    let node = query
        .iter(world)
        .find_map(|(child, dot, node)| {
            (child.0 == track && !dot.is_head_dot && (dot.x_dp - x_dp).abs() < 0.5).then_some(node)
        })
        .expect("wave dot");
    px(node.top)
}

#[test]
fn linear_wavy_track_animates_phase_and_freezes_under_reduced_motion() {
    let mut app = test_app_with_raised_clamp();
    let track = spawn_wavy_track(&mut app, false);
    let x = 90.0;
    let initial = wave_dot_top(&mut app, track, x);
    let state = progress_state(&app, track);
    assert_close(
        initial,
        12.0 + linear_wave_y_dp(x, 3.0, 24.0, state.wave_phase) - 2.0,
        EPS,
        "the spawned dot samples y = amp * sin(x / wavelength * τ + phase * τ)",
    );

    // A quarter wave shifts the sine by τ / 4, so the dot visibly moves.
    pump(&mut app, WAVE_DURATION_SECS * 0.25);
    let state = progress_state(&app, track);
    assert_close(state.wave_phase, 0.25, EPS, "quarter wave phase");
    let moved = wave_dot_top(&mut app, track, x);
    assert!(
        (moved - initial).abs() > 0.5,
        "the wave travels instead of staying static: {moved} vs {initial}"
    );
    assert_close(
        moved,
        12.0 + linear_wave_y_dp(x, 3.0, 24.0, 0.25) - 2.0,
        EPS,
        "the frame system follows the state phase",
    );

    // One full 1.8 s wave cycle returns every dot to its spawn position.
    pump(&mut app, WAVE_DURATION_SECS * 0.75);
    let state = progress_state(&app, track);
    // Floating-point accumulation can land a hair below 1.0 instead of
    // wrapping to 0; both ends of the period describe the same wave.
    let phase = state.wave_phase;
    assert!(
        phase < 1e-3 || (1.0 - phase) < 1e-3,
        "the phase wraps after a full cycle, got {phase}"
    );
    assert_close(
        wave_dot_top(&mut app, track, x),
        initial,
        EPS,
        "a full wave cycle restores the sampled sine",
    );

    // Reduced Motion advances no phase, so the same dots stay put.
    let mut reduced = test_app_with_raised_clamp();
    let reduced_track = spawn_wavy_track(&mut reduced, true);
    let frozen = wave_dot_top(&mut reduced, reduced_track, x);
    pump(&mut reduced, 1.0);
    let state = progress_state(&reduced, reduced_track);
    assert_eq!(state.wave_phase, 0.0);
    assert_close(
        wave_dot_top(&mut reduced, reduced_track, x),
        frozen,
        EPS,
        "Reduced Motion freezes the wavy track",
    );
}

/// Pins the determinate wavy frame against the Flutter gallery reference
/// (`communication.dart:582,619-622,637-653,692-694`): phase pinned at zero,
/// the sine clipped at the value, and a 5 dp head dot centred on the sine
/// path at `value × width`. Two updates at different times must leave every
/// dot exactly where it spawned.
#[test]
fn linear_wavy_determinate_track_is_static_with_head_dot_at_value() {
    let mut app = test_app_with_raised_clamp();
    let state = Md3ProgressIndicator::linear()
        .determinate(0.65)
        .wavy()
        .with_track_height(6.0)
        .with_end_stop()
        .build();
    let track = spawn_wavy_track_with_state(&mut app, &state, 45);

    let (left, top, width, height) =
        wave_head_dot_geometry(&mut app, track).expect("determinate head dot");
    assert_close(width, WAVE_HEAD_DOT_DIAMETER_DP, EPS, "head dot diameter");
    assert_close(height, WAVE_HEAD_DOT_DIAMETER_DP, EPS, "head dot diameter");
    assert_close(
        left,
        180.0f32.mul_add(0.65, -2.5),
        EPS,
        "head dot centred at the value",
    );
    let expected_top = WAVE_HEAD_DOT_DIAMETER_DP
        .mul_add(-0.5, 12.0 + linear_wave_y_dp(180.0 * 0.65, 3.0, 24.0, 0.0));
    assert_close(
        top,
        expected_top,
        EPS,
        "head dot centred on the static sine",
    );
    // 45 dots at t = index / 44: index <= 0.65 * 44 = 28.6 stays active.
    assert_eq!(active_wave_dot_count(&mut app, track), 29);
    let dot_top = wave_dot_top(&mut app, track, 90.0);

    // Reaching a quarter wave cycle must not move a determinate track.
    pump(&mut app, WAVE_DURATION_SECS * 0.25);
    pump(&mut app, 1.0);
    let state = progress_state(&app, track);
    assert_eq!(state.wave_phase, 0.0, "determinate wave phase stays frozen");
    assert_eq!(state.effective_wave_phase(), 0.0);
    let (moved_left, moved_top, _, _) =
        wave_head_dot_geometry(&mut app, track).expect("determinate head dot");
    assert_close(
        moved_left,
        left,
        EPS,
        "head dot does not travel when determinate",
    );
    assert_close(
        moved_top,
        top,
        EPS,
        "head dot does not bob when determinate",
    );
    assert_close(
        wave_dot_top(&mut app, track, 90.0),
        dot_top,
        EPS,
        "determinate sine dots do not travel",
    );
    assert_eq!(active_wave_dot_count(&mut app, track), 29);

    // Without the end stop there is no head dot, matching `showStop: false`.
    let mut no_stop_app = test_app_with_raised_clamp();
    let no_stop = Md3ProgressIndicator::linear()
        .determinate(0.65)
        .wavy()
        .with_track_height(6.0)
        .without_end_stop()
        .build();
    let no_stop_track = spawn_wavy_track_with_state(&mut no_stop_app, &no_stop, 45);
    assert!(
        wave_head_dot_geometry(&mut no_stop_app, no_stop_track).is_none(),
        "without_end_stop suppresses the wavy head dot"
    );
}

/// Pins the indeterminate wavy sweep against the Flutter gallery reference
/// (`communication.dart:573-575,619-622,692-694`): the fill sweeps
/// `0.0..1.0` linearly every 1400 ms and wraps, the wave phase cycles over
/// 1800 ms on top of it, and the head dot travels with the fill. Before the
/// fix this track stood at a constant full width with only the sine moving.
#[test]
fn linear_wavy_indeterminate_track_sweeps_fill_and_wraps() {
    let mut app = test_app_with_raised_clamp();
    let state = Md3ProgressIndicator::linear()
        .indeterminate()
        .wavy()
        .with_track_height(6.0)
        .with_end_stop()
        .build();
    let track = spawn_wavy_track_with_state(&mut app, &state, 45);

    // t = 0: the sweep has not started, only the leading dot is active.
    let (left, _, _, _) = wave_head_dot_geometry(&mut app, track).expect("head dot");
    assert_close(left, -2.5, EPS, "head dot starts at the leading edge");
    assert_eq!(active_wave_dot_count(&mut app, track), 1);

    // t = 0.7 s: half the 1400 ms fill sweep, wave phase 0.7 / 1.8.
    pump(&mut app, 0.7);
    let state = progress_state(&app, track);
    assert!(
        (state.wave_fill_fraction(false).expect("fill") - 0.5).abs() < 1e-3,
        "fill at 0.7s: {:?}",
        state.wave_fill_fraction(false)
    );
    assert!(
        (state.effective_wave_phase() - 0.7 / 1.8).abs() < 1e-3,
        "wave phase at 0.7s: {}",
        state.effective_wave_phase()
    );
    let (left, top, _, _) = wave_head_dot_geometry(&mut app, track).expect("head dot");
    assert_close(
        left,
        180.0f32.mul_add(0.5, -2.5),
        0.01,
        "head dot follows the fill",
    );
    assert_close(
        top,
        12.0 + linear_wave_y_dp(90.0, 3.0, 24.0, state.effective_wave_phase()) - 2.5,
        0.01,
        "head dot rides the travelling sine",
    );
    // The dot exactly at t = 0.5 is on the clip boundary, so its inclusion
    // depends on the last f32 rounding of the accumulated phase.
    assert!(
        (22..=23).contains(&active_wave_dot_count(&mut app, track)),
        "fill covers the first half of the dots"
    );

    // t = 1.4 s: the fill wraps back to the start of its sweep while the
    // 1800 ms wave phase keeps its own cycle.
    pump(&mut app, WAVE_INDETERMINATE_FILL_DURATION_SECS - 0.7);
    let state = progress_state(&app, track);
    let fill = state.wave_fill_fraction(false).expect("fill at wrap");
    assert!(
        fill < 1e-3 || (1.0 - fill) < 1e-3,
        "fill wraps at 1.4s, got {fill}"
    );
    assert!(
        (state.effective_wave_phase() - 1.4 / 1.8).abs() < 1e-3,
        "wave phase at the fill wrap: {}",
        state.effective_wave_phase()
    );

    // t = 1.75 s: a quarter through the next sweep.
    pump(&mut app, 0.35);
    let state = progress_state(&app, track);
    assert!(
        (state.wave_fill_fraction(false).expect("fill") - 0.25).abs() < 1e-3,
        "fill at 1.75s: {:?}",
        state.wave_fill_fraction(false)
    );
    let (left, _, _, _) = wave_head_dot_geometry(&mut app, track).expect("head dot");
    assert_close(
        left,
        180.0f32.mul_add(0.25, -2.5),
        0.01,
        "head dot restarts its travel",
    );
    assert!(
        (11..=12).contains(&active_wave_dot_count(&mut app, track)),
        "fill covers the first quarter of the dots after the wrap"
    );

    // Reduced Motion keeps the crate's static reference frame: phase zero,
    // fill unclipped (all 45 dots active), head dot at the trailing edge.
    let mut reduced_app = test_app_with_raised_clamp();
    reduced_app
        .world_mut()
        .resource_mut::<Md3Theme>()
        .reduced_motion = true;
    let reduced_state = Md3ProgressIndicator::linear()
        .indeterminate()
        .wavy()
        .with_track_height(6.0)
        .with_end_stop()
        .build();
    let reduced_track = spawn_wavy_track_with_state(&mut reduced_app, &reduced_state, 45);
    pump(&mut reduced_app, 1.0);
    let state = progress_state(&reduced_app, reduced_track);
    assert_eq!(state.wave_phase, 0.0);
    assert_eq!(state.wave_fill_fraction(true), None);
    assert_eq!(active_wave_dot_count(&mut reduced_app, reduced_track), 45);
    let (left, top, _, _) =
        wave_head_dot_geometry(&mut reduced_app, reduced_track).expect("head dot");
    assert_close(
        left,
        180.0 - 2.5,
        EPS,
        "reduced head dot at the trailing edge",
    );
    assert_close(
        top,
        12.0 + linear_wave_y_dp(180.0, 3.0, 24.0, 0.0) - 2.5,
        EPS,
        "reduced head dot on the static sine",
    );
}

/// Asserts how many children of `parent` bind each token, and that every
/// child paints the colour of the token it binds.
fn assert_dot_tokens(app: &App, parent: Entity, expected: &[(SemanticToken, usize)], step: &str) {
    let scheme = current_theme(app).color_scheme();
    let world = app.world();
    let children = world.get::<Children>(parent).expect("wave dots");
    let tokens: Vec<SemanticToken> = children
        .iter()
        .copied()
        .map(|child| {
            let token = world
                .get::<ThemeBackgroundColor>(child)
                .expect("dot binding")
                .0;
            assert_eq!(
                world.get::<BackgroundColor>(child).map(|color| color.0),
                Some(scheme.color(token)),
                "{step}: the dot paints its bound token"
            );
            token
        })
        .collect();
    for (token, count) in expected {
        assert_eq!(
            tokens.iter().filter(|bound| *bound == token).count(),
            *count,
            "{step}: dots bound to {token:?}"
        );
    }
    let total: usize = expected.iter().map(|(_, count)| count).sum();
    assert_eq!(tokens.len(), total, "{step}: no dot binds another token");
}

/// Inactive dots and the stop dot bind the roles of the indicator theme, so
/// the theme sync and the wave painter agree on the colour.
#[test]
fn wavy_progress_dots_keep_the_indicator_theme_colors() {
    let mut app = test_app_with_raised_clamp();
    let theme_data = Md3ProgressIndicatorThemeData {
        color: Some(SemanticToken::Error),
        track_color: Some(SemanticToken::Tertiary),
        stop_color: Some(SemanticToken::Secondary),
    };
    let [linear, ring] = [
        Md3ProgressIndicator::linear(),
        Md3ProgressIndicator::circular(),
    ]
    .map(|indicator| {
        let indicator = indicator
            .determinate(0.5)
            .wavy()
            .with_end_stop()
            .theme_data(theme_data.clone());
        spawn_widget(&mut app, |commands, parent, theme| {
            indicator.spawn(commands, parent, theme)
        })
    });
    let assert_all = |app: &App, step: &str| {
        for (parent, active, inactive) in [(linear, 23, 22), (ring, 12, 12)] {
            let expected = [
                (SemanticToken::Error, active),
                (SemanticToken::Tertiary, inactive),
                (SemanticToken::Secondary, 1),
            ];
            assert_dot_tokens(app, parent, &expected, step);
        }
    };

    assert_all(&app, "spawn");
    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    assert_all(&app, "after several frames");
    app.world_mut().resource_mut::<Md3Theme>().mode = ThemeMode::Dark;
    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    assert_all(&app, "after a brightness change");
}
