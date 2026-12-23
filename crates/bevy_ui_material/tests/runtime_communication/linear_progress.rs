use super::common::{
    assert_close, current_theme, percent, progress_state, pump, px, spawn_widget,
    test_app_with_raised_clamp,
};

use super::{EPS, active_wave_dot_count, wave_head_dot_geometry};

use bevy::app::App;
use bevy::color::Color;
use std::time::Duration;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::Without;

use bevy::prelude::{BackgroundColor, Node, Val};

use bevy::ui::BorderRadius;

use bevy_ui_material::components::communication::indicators::linear_wave_y_dp;

use bevy_ui_material::components::communication::{
    INDETERMINATE_DURATION_SECS, Md3ProgressEndStop, Md3ProgressIndicator, Md3ProgressState,
    WAVE_DURATION_SECS, WAVE_HEAD_DOT_DIAMETER_DP,
};

use bevy_ui_material::core::a11y::Md3A11yMeta;

use bevy_ui_material::{
    Md3ProgressIndicatorThemeData, Md3Theme, SemanticToken, ThemeBackgroundColor, ThemeMode,
};

/// Returns every primary fill bar below `parent` in declaration order.
fn progress_fill_children(app: &mut App, parent: Entity) -> Vec<Entity> {
    let world = app.world_mut();
    let mut query = world
        .query_filtered::<(Entity, &ChildOf, &ThemeBackgroundColor), Without<Md3ProgressEndStop>>();
    let mut fills: Vec<(usize, Entity)> = query
        .iter(world)
        .filter_map(|(entity, child_of, marker)| {
            (child_of.0 == parent && marker.0 == SemanticToken::Primary)
                .then_some((entity.index().index() as usize, entity))
        })
        .collect();
    fills.sort_by_key(|(index, _)| *index);
    fills.into_iter().map(|(_, entity)| entity).collect()
}

/// Returns the accessible stop dot below `parent`, if one was spawned.
fn progress_end_stop(app: &mut App, parent: Entity) -> Option<Entity> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &ChildOf, &Md3ProgressEndStop)>();
    query
        .iter(world)
        .find_map(|(entity, child_of, _)| (child_of.0 == parent).then_some(entity))
}

/// The phase an indeterminate indicator must reach after `seconds`.
fn expected_indeterminate_phase(seconds: f32) -> f32 {
    let delta = Duration::from_secs_f32(seconds).as_secs_f32() / INDETERMINATE_DURATION_SECS;
    delta - delta.floor()
}

// ---------------------------------------------------------------------------
// Progress indicators
// ---------------------------------------------------------------------------

#[test]
fn determinate_progress_keeps_value_and_spawn_geometry() {
    let mut app = test_app_with_raised_clamp();
    let track = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.4)
            .wavy()
            .with_end_stop()
            .with_track_height(6.0)
            .spawn(commands, parent, theme)
    });

    // M3 progress indicators: a determinate indicator communicates how much of
    // a known process is complete; the value must not animate on its own.
    let state = progress_state(&app, track);
    assert_eq!(state.value(), Some(0.4));
    assert_eq!(state.percent(), Some(40));
    assert_close(state.fill_fraction(), 0.4, EPS, "fill fraction");
    assert!(state.is_wavy());
    assert_close(state.wave_amplitude_dp(), 3.0, EPS, "wavy amplitude");
    assert_eq!(state.phase, 0.0, "determinate phase starts at zero");
    assert_eq!(
        state.end_stop().map(|stop| stop.offset_fraction),
        Some(1.0),
        "the accessible end stop sits on the trailing edge"
    );

    // Spawn geometry mirrors the wavy state: a transparent 100 %-minimum
    // track tall enough for the wave (minimum height = track height 6 dp +
    // one 4 dp dot of padding top and bottom = 14 dp) carrying sampled sine
    // dots clipped at 40 %, with the head dot centred on the sine at the
    // value. The flat geometry pin (100 % x track-height track with a
    // percent fill bar) is covered by the flat spawns in the surrounding
    // tests.
    let track_node = app.world().entity(track).get::<Node>().expect("track node");
    assert_eq!(track_node.width, Val::Auto, "loose track width");
    assert_close(percent(track_node.min_width), 100.0, EPS, "track min width");
    assert_eq!(track_node.height, Val::Auto, "loose track height");
    assert_close(
        px(track_node.min_height),
        14.0,
        EPS,
        "wavy track min height",
    );
    assert_eq!(
        track_node.border_radius.top_left.x,
        Val::Px(0.0),
        "2023 style paints square track corners (Flutter null radius)"
    );
    let background = app
        .world()
        .entity(track)
        .get::<BackgroundColor>()
        .expect("track background");
    assert_eq!(
        background.0,
        Color::NONE,
        "wavy track itself is transparent"
    );

    let (head_left, head_top, head_width, _) =
        wave_head_dot_geometry(&mut app, track).expect("wavy head dot at the value");
    assert_close(
        head_width,
        WAVE_HEAD_DOT_DIAMETER_DP,
        EPS,
        "head dot diameter",
    );
    assert_close(
        head_left,
        180.0f32.mul_add(0.4, -2.5),
        EPS,
        "head dot centred at the value",
    );
    assert_close(
        head_top,
        7.0 + linear_wave_y_dp(180.0 * 0.4, 3.0, 24.0, 0.0) - 2.5,
        EPS,
        "head dot centred on the static sine",
    );
    // 45 sampled dots at t = index / 44: index <= 0.4 * 44 = 17.6 stays active.
    assert_eq!(active_wave_dot_count(&mut app, track), 18);
    assert!(
        progress_end_stop(&mut app, track).is_some(),
        "the explicitly requested end stop is painted for a determinate value"
    );

    let without_stop = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.4)
            .without_end_stop()
            .spawn(commands, parent, theme)
    });
    assert!(
        progress_end_stop(&mut app, without_stop).is_none(),
        "without_end_stop suppresses the dot"
    );

    // Ten frames of arbitrary time must leave a determinate value untouched.
    for _ in 0..10 {
        pump(&mut app, 0.1);
    }
    let state = progress_state(&app, track);
    assert_eq!(state.value(), Some(0.4));
    assert_eq!(state.percent(), Some(40));
    // `advance` mirrors the value into the phase for determinate indicators
    // (`indicators.rs:560-583`).
    assert_close(state.phase, 0.4, EPS, "determinate phase mirrors the value");
    // A determinate wavy track never travels: the wave phase stays pinned at
    // the static reference frame across frames (`communication.dart:582,622`).
    assert_eq!(state.wave_phase, 0.0, "determinate wave phase frozen");
    assert_eq!(state.effective_wave_phase(), 0.0);

    // The wave painter also moves the head dot after a runtime value change
    // (`sync_progress_wave_nodes_system`).
    app.world_mut()
        .entity_mut(track)
        .get_mut::<Md3ProgressState>()
        .expect("progress state")
        .set_value(0.7);
    pump(&mut app, 0.0);
    let (head_left, _, _, _) =
        wave_head_dot_geometry(&mut app, track).expect("wavy head dot after value change");
    assert_close(
        head_left,
        180.0f32.mul_add(0.7, -2.5),
        EPS,
        "head dot follows a runtime value change",
    );
    // index <= 0.7 * 44 = 30.8 stays active after the change.
    assert_eq!(active_wave_dot_count(&mut app, track), 31);
}

/// Explicit colour overrides must survive `sync_theme_colors_system`: the
/// flat linear track/fill/stop and the determinate circular ticks/stop dot
/// paint the custom colour without a theme binding.
#[test]
fn progress_color_overrides_survive_theme_sync() {
    let track_color = Color::srgb_u8(11, 22, 33);
    let fill_color = Color::srgb_u8(201, 21, 22);
    let stop_color = Color::srgb_u8(23, 202, 24);

    let mut app = test_app_with_raised_clamp();
    let track = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.4)
            .with_end_stop()
            .with_color(fill_color)
            .with_track_color(track_color)
            .with_stop_color(stop_color)
            .spawn(commands, parent, theme)
    });
    pump(&mut app, 0.0);

    let stop = progress_end_stop(&mut app, track).expect("linear stop dot");
    let world = app.world();
    assert_eq!(
        world.get::<BackgroundColor>(track).map(|c| c.0),
        Some(track_color),
        "linear track keeps its override after theme sync"
    );
    assert!(
        world.get::<ThemeBackgroundColor>(track).is_none(),
        "overridden track carries no theme binding"
    );
    assert_eq!(
        world.get::<BackgroundColor>(stop).map(|c| c.0),
        Some(stop_color),
        "linear stop keeps its override after theme sync"
    );
    assert!(world.get::<ThemeBackgroundColor>(stop).is_none());
    let children: Vec<Entity> = world
        .get::<Children>(track)
        .into_iter()
        .flatten()
        .copied()
        .collect();
    let fills: Vec<Entity> = children
        .into_iter()
        .filter(|child| *child != stop)
        .collect();
    assert_eq!(fills.len(), 1, "determinate linear owns one fill bar");
    assert_eq!(
        world.get::<BackgroundColor>(fills[0]).map(|c| c.0),
        Some(fill_color),
        "linear fill keeps its override after theme sync"
    );
    assert!(
        world.get::<ThemeBackgroundColor>(fills[0]).is_none(),
        "overridden fill carries no theme binding"
    );

    // Determinate circular: ticks + stop dot keep overrides.
    let ring = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .determinate(0.5)
            .with_end_stop()
            .with_color(fill_color)
            .with_stop_color(stop_color)
            .spawn(commands, parent, theme)
    });
    pump(&mut app, 0.0);
    let ring_stop = progress_end_stop(&mut app, ring).expect("circular stop dot");
    let world = app.world();
    assert_eq!(
        world.get::<BackgroundColor>(ring_stop).map(|c| c.0),
        Some(stop_color),
        "circular stop keeps its override after theme sync"
    );
    assert!(world.get::<ThemeBackgroundColor>(ring_stop).is_none());
    let ring_children: Vec<Entity> = world
        .get::<Children>(ring)
        .into_iter()
        .flatten()
        .copied()
        .collect();
    let ticks: Vec<Entity> = ring_children
        .into_iter()
        .filter(|child| *child != ring_stop)
        .collect();
    assert_eq!(ticks.len(), 48, "determinate circular tick count");
    for tick in &ticks {
        assert_eq!(
            world.get::<BackgroundColor>(*tick).map(|c| c.0),
            Some(fill_color),
            "circular tick keeps its override after theme sync"
        );
        assert!(
            world.get::<ThemeBackgroundColor>(*tick).is_none(),
            "overridden tick carries no theme binding"
        );
    }
}

#[test]
fn indeterminate_progress_advances_with_time() {
    let mut app = test_app_with_raised_clamp();
    let track = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .indeterminate()
            .spawn(commands, parent, theme)
    });

    // M3 progress indicators: the indeterminate variant animates continuously
    // because the completion time is unknown.
    let state = progress_state(&app, track);
    assert!(state.is_indeterminate());
    assert_eq!(state.value(), None);
    assert_eq!(state.percent(), None);
    assert_eq!(state.phase, 0.0);
    assert_eq!(state.wave_phase, 0.0);

    // One full cycle of `INDETERMINATE_DURATION_SECS` (1.8 s) per phase wrap;
    // source: `Md3ProgressState::advance` (`indicators.rs`) and
    // `INDETERMINATE_DURATION_SECS` (Material's 1800 ms linear cycle).
    pump(&mut app, 0.35);
    let state = progress_state(&app, track);
    assert_close(
        state.phase,
        expected_indeterminate_phase(0.35),
        EPS,
        "fractional cycle after 0.35 s",
    );
    assert_close(state.phase, 0.35 / 1.8, EPS, "0.35 s / 1.8 s");
    // The wavy track runs on its own 1.8 s cycle (`WAVE_DURATION_SECS`,
    // `indicators.rs:74`); the plain linear spawn still advances it.
    let expected_wave = {
        let delta = Duration::from_secs_f32(0.35).as_secs_f32() / WAVE_DURATION_SECS;
        delta - delta.floor()
    };
    assert_close(
        state.wave_phase,
        expected_wave,
        EPS,
        "wave phase after 0.35 s",
    );
    assert_close(
        state.fill_fraction(),
        state.phase,
        EPS,
        "fill follows phase",
    );

    pump(&mut app, 0.35);
    let state = progress_state(&app, track);
    assert_close(
        state.phase,
        expected_indeterminate_phase(0.7),
        EPS,
        "fraction of a cycle after 0.7 s",
    );
    assert_close(state.phase, 0.7 / 1.8, EPS, "0.7 s / 1.8 s");

    // A jump beyond one cycle must still land inside `0.0..1.0` (fractional
    // part), not run past the end.
    let mut wrapped = test_app_with_raised_clamp();
    let wrapped_track = spawn_widget(&mut wrapped, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .indeterminate()
            .spawn(commands, parent, theme)
    });
    pump(&mut wrapped, 1.5);
    let state = progress_state(&wrapped, wrapped_track);
    assert_close(
        state.phase,
        expected_indeterminate_phase(1.5),
        EPS,
        "phase wraps once after 1.5 s",
    );
    assert!((0.0..1.0).contains(&state.phase));

    // The crate's sync system paints Material's two staggered bars
    // (`sync_progress_fill_nodes_system` + `progress_fill_segment`), so the
    // indeterminate preview moves instead of staying at its spawn width.
    let fills = progress_fill_children(&mut wrapped, wrapped_track);
    assert_eq!(fills.len(), 2, "indeterminate linear owns two bars");
    let mut total = 0.0;
    for fill in fills {
        let width = percent(app_node_width(&wrapped, fill));
        assert!((0.0..=100.0).contains(&width), "bar width stays bounded");
        total += width;
    }
    assert!(total > 0.0, "at least one bar is visible");
    assert!(total < 200.0, "the two bars never both fill the track");

    // The same mapping runs for the earlier app at 0.7 s.
    let fills = progress_fill_children(&mut app, track);
    assert_eq!(fills.len(), 2, "two bars after a normal frame");
}

/// Reads the `Node.width` of `entity`.
fn app_node_width(app: &App, entity: Entity) -> Val {
    app.world()
        .entity(entity)
        .get::<Node>()
        .expect("node")
        .width
}

#[test]
fn indeterminate_progress_matches_expected_phase_after_long_advance() {
    let mut app = test_app_with_raised_clamp();
    let track = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::circular()
            .indeterminate()
            .spawn(commands, parent, theme)
    });

    // A single 5 s frame must equal the wrapped 1.8 s cycle remainder.
    pump(&mut app, 5.0);
    let state = progress_state(&app, track);
    assert_close(
        state.phase,
        expected_indeterminate_phase(5.0),
        EPS,
        "phase after 5 s",
    );
    assert!(state.phase < 1.0);

    // M3: the indeterminate circular indicator keeps a three-quarter arc.
    // Circular sweep source: `indicators.rs:496-503`.
    assert_close(
        state.circular_sweep_radians(),
        0.75 * std::f32::consts::TAU,
        EPS,
        "three-quarter indeterminate sweep",
    );
}

#[test]
fn reduced_motion_freezes_progress_at_representative_phase() {
    let mut app = test_app_with_raised_clamp();
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = true;

    let indeterminate = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .indeterminate()
            .spawn(commands, parent, theme)
    });
    // Reduced motion has no continuous progress animation to show; the crate
    // freezes the indeterminate phase at a representative quarter cycle and
    // stops the wave (`indicators.rs:555-568`).
    pump(&mut app, 0.35);
    let state = progress_state(&app, indeterminate);
    assert_close(state.phase, 0.25, EPS, "frozen quarter cycle");
    assert_eq!(state.wave_phase, 0.0);

    pump(&mut app, 2.0);
    let state = progress_state(&app, indeterminate);
    assert_close(state.phase, 0.25, EPS, "still frozen after more time");
    assert_eq!(state.wave_phase, 0.0);

    // A determinate indicator under reduced motion simply mirrors its value.
    let determinate = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.4)
            .spawn(commands, parent, theme)
    });
    pump(&mut app, 1.0);
    let state = progress_state(&app, determinate);
    assert_close(state.phase, 0.4, EPS, "determinate rest state");
    assert_eq!(state.wave_phase, 0.0);
    assert_eq!(state.value(), Some(0.4), "the value itself is untouched");

    // Turning Reduced Motion off resumes the indeterminate cycle from the
    // frozen quarter: 0.25 + 0.35 / 1.8.
    app.world_mut().resource_mut::<Md3Theme>().reduced_motion = false;
    pump(&mut app, 0.35);
    let state = progress_state(&app, indeterminate);
    assert_close(
        state.phase,
        0.25 + 0.35 / 1.8,
        EPS,
        "resumed from the frozen phase",
    );
}

// ---------------------------------------------------------------------------
// Loading indicator
// ---------------------------------------------------------------------------

#[test]
fn progress_semantics_label_and_geometry_overrides() {
    let mut app = test_app_with_raised_clamp();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.5)
            .with_end_stop()
            .with_semantics_label("Upload progress")
            .with_semantics_value("half way")
            .with_track_radius(5.0)
            .with_stop_radius(3.0)
            .spawn(commands, parent, theme)
    });

    let a11y = app
        .world()
        .entity(bar)
        .get::<Md3A11yMeta>()
        .expect("progress a11y");
    assert_eq!(
        a11y.label.as_deref(),
        Some("Upload progress"),
        "semanticsLabel overrides the role-derived name"
    );
    assert_eq!(
        a11y.value_text.as_deref(),
        Some("half way"),
        "semanticsValue overrides the numeric range"
    );
    assert_eq!(
        app.world()
            .entity(bar)
            .get::<Node>()
            .map(|node| node.border_radius),
        Some(BorderRadius::all(Val::Px(5.0))),
        "the linear track honours the radius override"
    );
    let fill = progress_fill_children(&mut app, bar)
        .into_iter()
        .next()
        .expect("linear fill");
    assert_eq!(
        app.world()
            .entity(fill)
            .get::<Node>()
            .map(|node| node.border_radius),
        Some(BorderRadius::all(Val::Px(5.0))),
        "the fill follows the track radius"
    );
    let stop = progress_end_stop(&mut app, bar).expect("stop dot");
    assert_close(
        app.world()
            .entity(stop)
            .get::<Md3ProgressEndStop>()
            .expect("stop data")
            .diameter_dp,
        6.0,
        EPS,
        "stopIndicatorRadius maps to a 6 dp diameter",
    );
}

/// `set_value` on a determinate progress state drives the accessibility
/// numeric range: value (and `value_text` percentage) follow the new value.
#[test]
fn progress_range_follows_set_value() {
    let mut app = test_app_with_raised_clamp();
    let bar = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.25)
            .spawn(commands, parent, theme)
    });
    pump(&mut app, 0.0);

    let meta = app
        .world()
        .entity(bar)
        .get::<Md3A11yMeta>()
        .expect("progress a11y meta");
    assert_eq!(meta.numeric_value, Some(25.0), "percent scale");
    assert_eq!(meta.numeric_min, Some(0.0));
    assert_eq!(meta.numeric_max, Some(100.0));

    app.world_mut()
        .get_mut::<Md3ProgressState>(bar)
        .expect("progress state")
        .set_value(0.75);
    pump(&mut app, 0.0);

    let meta = app
        .world()
        .entity(bar)
        .get::<Md3A11yMeta>()
        .expect("progress a11y meta");
    assert_eq!(
        meta.numeric_value,
        Some(75.0),
        "the a11y numeric range follows set_value (percent scale)"
    );
    assert_eq!(meta.numeric_min, Some(0.0));
    assert_eq!(meta.numeric_max, Some(100.0));
    assert_eq!(
        progress_state(&app, bar).value(),
        Some(0.75),
        "the state itself reports the new value"
    );
}

/// The theme track role must survive theme sync: the ungapped
/// linear track binds `theme_track_token`, not a hard-coded
/// `SecondaryContainer`, so several frames and a brightness flip keep the
/// configured colour (resolved against the new scheme).
#[test]
fn progress_track_theme_color_survives_theme_sync_and_brightness_change() {
    let theme_data = Md3ProgressIndicatorThemeData {
        color: Some(SemanticToken::Error),
        track_color: Some(SemanticToken::Tertiary),
        stop_color: Some(SemanticToken::Secondary),
    };
    let mut app = test_app_with_raised_clamp();
    let track = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.5)
            .with_end_stop()
            .theme_data(theme_data)
            .spawn(commands, parent, theme)
    });
    let default_track = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.5)
            .spawn(commands, parent, theme)
    });
    for _ in 0..3 {
        pump(&mut app, 0.1);
    }

    let assert_paint =
        |app: &App, track: Entity, fill_token: SemanticToken, stop_token: SemanticToken| {
            let scheme = current_theme(app).color_scheme();
            let world = app.world();
            assert_eq!(
                world.get::<ThemeBackgroundColor>(track).map(|t| t.0),
                Some(SemanticToken::Tertiary),
                "linear track keeps the theme track token"
            );
            assert_eq!(
                world.get::<BackgroundColor>(track).map(|c| c.0),
                Some(scheme.color(SemanticToken::Tertiary)),
                "linear track paints the theme track colour"
            );
            let children: Vec<Entity> = world
                .get::<Children>(track)
                .into_iter()
                .flatten()
                .copied()
                .collect();
            for child in children {
                if let Some(token) = world.get::<ThemeBackgroundColor>(child).map(|t| t.0) {
                    assert_eq!(
                        world.get::<BackgroundColor>(child).map(|c| c.0),
                        Some(scheme.color(token))
                    );
                    assert!(
                        token == fill_token || token == stop_token,
                        "unexpected token {token:?}"
                    );
                }
            }
        };
    assert_paint(&app, track, SemanticToken::Error, SemanticToken::Secondary);
    // Default (no theme_data) stays SecondaryContainer.
    {
        let scheme = current_theme(&app).color_scheme();
        let world = app.world();
        assert_eq!(
            world
                .get::<ThemeBackgroundColor>(default_track)
                .map(|t| t.0),
            Some(SemanticToken::SecondaryContainer)
        );
        assert_eq!(
            world.get::<BackgroundColor>(default_track).map(|c| c.0),
            Some(scheme.color(SemanticToken::SecondaryContainer))
        );
    }

    // Runtime state change keeps the configured token.
    app.world_mut()
        .get_mut::<Md3ProgressState>(track)
        .expect("progress state")
        .set_value(0.75);
    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    assert_paint(&app, track, SemanticToken::Error, SemanticToken::Secondary);

    // Brightness change re-resolves the same tokens against the dark scheme.
    app.world_mut().resource_mut::<Md3Theme>().mode = ThemeMode::Dark;
    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    assert_paint(&app, track, SemanticToken::Error, SemanticToken::Secondary);
    {
        let scheme = current_theme(&app).color_scheme();
        let world = app.world();
        assert_eq!(
            world
                .get::<ThemeBackgroundColor>(default_track)
                .map(|t| t.0),
            Some(SemanticToken::SecondaryContainer)
        );
        assert_eq!(
            world.get::<BackgroundColor>(default_track).map(|c| c.0),
            Some(scheme.color(SemanticToken::SecondaryContainer)),
            "default track follows brightness as SecondaryContainer"
        );
    }
}

/// Gapped (post-2023) linear segments own the track paint: they must bind
/// the theme track token too, through sync, a runtime value
/// change, and a brightness flip.
#[test]
fn progress_gapped_segments_keep_theme_track_color() {
    let theme_data = Md3ProgressIndicatorThemeData {
        color: Some(SemanticToken::Error),
        track_color: Some(SemanticToken::Tertiary),
        stop_color: Some(SemanticToken::Secondary),
    };
    let mut app = test_app_with_raised_clamp();
    let track = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.5)
            .year2023(false)
            .theme_data(theme_data)
            .spawn(commands, parent, theme)
    });
    let default_track = spawn_widget(&mut app, |commands, parent, theme| {
        Md3ProgressIndicator::linear()
            .determinate(0.5)
            .year2023(false)
            .spawn(commands, parent, theme)
    });

    let segment_of = |app: &mut App, track: Entity| -> Entity {
        let world = app.world();
        let children: Vec<Entity> = world
            .get::<Children>(track)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        children
            .into_iter()
            .find(|child| {
                matches!(
                    world.get::<ThemeBackgroundColor>(*child).map(|t| t.0),
                    Some(SemanticToken::Tertiary | SemanticToken::SecondaryContainer)
                )
            })
            .expect("gapped track segment")
    };
    let assert_segment = |app: &mut App, track: Entity, segment: Entity| {
        let scheme = current_theme(app).color_scheme();
        let world = app.world();
        assert!(
            world.get::<ThemeBackgroundColor>(track).is_none(),
            "gapped container stays transparent without a track binding"
        );
        assert_eq!(
            world.get::<BackgroundColor>(track).map(|c| c.0),
            Some(Color::NONE)
        );
        assert_eq!(
            world.get::<ThemeBackgroundColor>(segment).map(|t| t.0),
            Some(SemanticToken::Tertiary),
            "gapped segment keeps the theme track token"
        );
        assert_eq!(
            world.get::<BackgroundColor>(segment).map(|c| c.0),
            Some(scheme.color(SemanticToken::Tertiary)),
            "gapped segment paints the theme track colour"
        );
    };

    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    let segment = segment_of(&mut app, track);
    assert_segment(&mut app, track, segment);
    // Default gapped segment stays SecondaryContainer.
    {
        let scheme = current_theme(&app).color_scheme();
        let default_segment = segment_of(&mut app, default_track);
        let world = app.world();
        assert_eq!(
            world
                .get::<ThemeBackgroundColor>(default_segment)
                .map(|t| t.0),
            Some(SemanticToken::SecondaryContainer)
        );
        assert_eq!(
            world.get::<BackgroundColor>(default_segment).map(|c| c.0),
            Some(scheme.color(SemanticToken::SecondaryContainer))
        );
    }

    app.world_mut()
        .get_mut::<Md3ProgressState>(track)
        .expect("progress state")
        .set_value(0.25);
    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    assert_segment(&mut app, track, segment);

    app.world_mut().resource_mut::<Md3Theme>().mode = ThemeMode::Dark;
    for _ in 0..3 {
        pump(&mut app, 0.1);
    }
    assert_segment(&mut app, track, segment);
}

/// The stop dot does not follow a themed indicator colour; it falls back to
/// `primary` like Flutter's `stopIndicatorColor` (issue #144).
#[test]
fn stop_dot_ignores_the_themed_indicator_colour() {
    let state = |color, stop_color| {
        let theme_data = Md3ProgressIndicatorThemeData {
            color,
            stop_color,
            ..Default::default()
        };
        let mut app = test_app_with_raised_clamp();
        let track = spawn_widget(&mut app, |commands, parent, theme| {
            Md3ProgressIndicator::linear()
                .determinate(0.5)
                .with_end_stop()
                .theme_data(theme_data)
                .spawn(commands, parent, theme)
        });
        app.world()
            .get::<Md3ProgressState>(track)
            .expect("state")
            .clone()
    };
    let themed = state(Some(SemanticToken::Tertiary), None);
    assert_eq!(themed.indicator_paint_token(), SemanticToken::Tertiary);
    assert_eq!(themed.stop_paint_token(), SemanticToken::Primary);
    let stop = state(Some(SemanticToken::Tertiary), Some(SemanticToken::Error));
    assert_eq!(stop.stop_paint_token(), SemanticToken::Error);
}
