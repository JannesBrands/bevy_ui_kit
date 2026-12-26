use super::common::{
    assert_close, current_theme, loading_state, pump, px, spawn_widget, test_app_with_raised_clamp,
};

use super::EPS;

use bevy::app::{App, Last};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use bevy::prelude::{BackgroundColor, Node, Val};

use bevy_ui_material::components::communication::{
    LOADING_CONTAINER_SIZE_DP, LOADING_MORPH_INTERVAL_SECS, Md3LoadingIndicator,
    Md3LoadingIndicatorState, loading_scale_factor,
};
use bevy_ui_material::{Md3FilledPolygonPaint, Md3Theme, SemanticToken};

/// Returns the single painted child of a loading indicator.
fn paint_node(app: &App, loading: Entity) -> Entity {
    app.world()
        .get::<Children>(loading)
        .and_then(|children| children.iter().next().copied())
        .expect("loading paint node")
}

fn paint_of(app: &App, loading: Entity) -> Md3FilledPolygonPaint {
    let node = paint_node(app, loading);
    *app.world()
        .get::<Md3FilledPolygonPaint>(node)
        .expect("filled polygon paint")
}

#[test]
fn loading_indicator_spawns_filled_polygon_paint() {
    let mut app = test_app_with_raised_clamp();
    let loading = spawn_widget(&mut app, |commands, parent, theme| {
        Md3LoadingIndicator::contained().spawn(commands, parent, theme)
    });

    let node = app
        .world()
        .entity(loading)
        .get::<Node>()
        .expect("container");
    assert_close(px(node.width), 48.0, EPS, "container width");
    assert_close(px(node.height), 48.0, EPS, "container height");
    assert_eq!(node.border_radius.top_left.x, Val::Px(24.0));
    let scheme = current_theme(&app).color_scheme();
    assert_eq!(
        app.world()
            .entity(loading)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(scheme.primary_container),
        "contained container uses PrimaryContainer"
    );

    let paint_entity = paint_node(&app, loading);
    let paint_node = app
        .world()
        .entity(paint_entity)
        .get::<Node>()
        .expect("paint node");
    assert_close(
        px(paint_node.width),
        48.0,
        EPS,
        "paint node fills the container",
    );
    assert!(
        app.world()
            .get::<Children>(paint_entity)
            .is_none_or(|c| c.is_empty()),
        "one shader node, no tick children"
    );

    let paint = paint_of(&app, loading);
    assert_eq!(
        paint.fill_token,
        Some(SemanticToken::OnPrimaryContainer),
        "contained fill uses OnPrimaryContainer"
    );
    assert_close(
        paint.node_size_dp,
        LOADING_CONTAINER_SIZE_DP,
        EPS,
        "node size",
    );
    assert!(
        paint.bound_radius_dp > 14.0 && paint.bound_radius_dp <= 19.5,
        "bound radius of the first shape: {}",
        paint.bound_radius_dp
    );
    // Every point lies inside the bounding circle.
    for point in &paint.points {
        assert!(
            point.length() <= paint.bound_radius_dp + 1e-4,
            "point {point} outside bound {}",
            paint.bound_radius_dp
        );
    }

    // Uncontained: transparent container, Primary fill.
    let mut app2 = test_app_with_raised_clamp();
    let loading2 = spawn_widget(&mut app2, |commands, parent, theme| {
        Md3LoadingIndicator::uncontained().spawn(commands, parent, theme)
    });
    assert_eq!(
        app2.world()
            .entity(loading2)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(bevy::color::Color::NONE),
        "uncontained container is transparent"
    );
    assert_eq!(
        paint_of(&app2, loading2).fill_token,
        Some(SemanticToken::Primary),
        "uncontained fill uses Primary"
    );
    let scheme2 = current_theme(&app2).color_scheme();
    let state = loading_state(&app2, loading2);
    assert_eq!(state.content_color(&scheme2), scheme2.primary);
    assert_eq!(state.content_token(), SemanticToken::Primary);
}

#[test]
fn loading_indicator_cycles_morphs_with_spring_and_rotation() {
    let mut app = test_app_with_raised_clamp();
    let loading = spawn_widget(&mut app, |commands, parent, theme| {
        Md3LoadingIndicator::uncontained().spawn(commands, parent, theme)
    });

    // At rest: first morph (SoftBurst -> Cookie9Sided), spring at 0,
    // rotation is the initial quarter turn.
    let state = loading_state(&app, loading);
    assert!(!state.is_contained());
    assert!(state.is_active());
    assert_eq!(state.shape_index(), 0);
    assert_close(state.spring_progress(), 0.0, EPS, "spring starts at 0");
    assert_close(state.rotation_degrees(), 90.0, EPS, "initial quarter turn");

    // Spring closed form (damping 0.6, stiffness 200): overshoots
    // past 1 around 0.28 s and is still not clamped at the boundary.
    pump(&mut app, 0.2);
    let state = loading_state(&app, loading);
    assert_eq!(state.shape_index(), 0);
    assert_close(state.spring_progress(), 1.0111, 0.002, "spring at 0.2 s");

    // Past the 650 ms interval: next morph, spring restarted (0.7 s
    // total, so 0.05 s into morph 1).
    pump(&mut app, 0.5);
    let state = loading_state(&app, loading);
    assert_eq!(state.shape_index(), 1, "second morph after 650 ms");
    assert_close(
        state.spring_progress(),
        0.1847,
        0.002,
        "spring at 0.05 s of morph 1",
    );

    // Rotation formula at a known pose: local 0.3 s, global 0.3 s into
    // morph 0 gives spring(0.3)*90 + 90 + 360*0.3/4.666 = 211.3034 deg.
    let mut posed = Md3LoadingIndicator::uncontained().build();
    posed.morph_elapsed_secs = 0.3;
    posed.global_elapsed_secs = 0.3;
    assert_close(posed.rotation_degrees(), 211.3034, 0.01, "rotation formula");

    // The shape sequence wraps after seven morphs (4.55 s).
    let mut app3 = test_app_with_raised_clamp();
    let loading3 = spawn_widget(&mut app3, |commands, parent, theme| {
        Md3LoadingIndicator::uncontained().spawn(commands, parent, theme)
    });
    for _ in 0..7 {
        pump(&mut app3, LOADING_MORPH_INTERVAL_SECS);
    }
    let state = loading_state(&app3, loading3);
    assert_eq!(state.shape_index(), 0, "sequence wraps to SoftBurst");
    assert!(
        (loading_scale_factor() - 0.865_584).abs() < 1e-4,
        "scale factor {}",
        loading_scale_factor()
    );
}

#[test]
fn loading_indicator_pause_resume_and_reduced_motion() {
    // Paused: clocks and paint do not move.
    let mut app = test_app_with_raised_clamp();
    let loading = spawn_widget(&mut app, |commands, parent, theme| {
        Md3LoadingIndicator::contained()
            .inactive()
            .spawn(commands, parent, theme)
    });
    pump(&mut app, 1.0);
    let state = loading_state(&app, loading);
    assert!(!state.is_active());
    assert_close(state.morph_elapsed_secs, 0.0, EPS, "paused morph clock");
    assert_close(state.global_elapsed_secs, 0.0, EPS, "paused global clock");
    let paused_paint = paint_of(&app, loading);

    // Resume continues from the paused frame.
    app.world_mut()
        .entity_mut(loading)
        .get_mut::<Md3LoadingIndicatorState>()
        .expect("loading state")
        .set_active(true);
    pump(&mut app, 0.3);
    let state = loading_state(&app, loading);
    assert_close(state.morph_elapsed_secs, 0.3, 0.01, "resumed morph clock");
    assert_ne!(
        paint_of(&app, loading).points,
        paused_paint.points,
        "resume moves the outline"
    );

    // Pause again mid-morph: the shape stands still where it is.
    app.world_mut()
        .entity_mut(loading)
        .get_mut::<Md3LoadingIndicatorState>()
        .expect("loading state")
        .set_active(false);
    let held = paint_of(&app, loading);
    pump(&mut app, 1.0);
    assert_eq!(
        paint_of(&app, loading).points,
        held.points,
        "paused shape stands still"
    );

    // Reduced Motion: first shape, no morph progress beyond the spring
    // start, clocks at zero.
    let mut reduced_app = test_app_with_raised_clamp();
    reduced_app
        .world_mut()
        .resource_mut::<Md3Theme>()
        .reduced_motion = true;
    let reduced = spawn_widget(&mut reduced_app, |commands, parent, theme| {
        Md3LoadingIndicator::contained().spawn(commands, parent, theme)
    });
    pump(&mut reduced_app, 2.0);
    let state = loading_state(&reduced_app, reduced);
    assert_eq!(state.shape_index(), 0, "first shape under Reduced Motion");
    assert_close(state.spring_progress(), 0.0, EPS, "no morph progress");
    assert_close(state.morph_elapsed_secs, 0.0, EPS, "morph clock reset");
    assert_close(state.global_elapsed_secs, 0.0, EPS, "global clock reset");
    let fresh = Md3LoadingIndicator::contained().build();
    assert_eq!(
        paint_of(&reduced_app, reduced).points,
        fresh.filled_paint().points,
        "Reduced Motion paints the first shape at rest"
    );
}

/// Per-frame `Changed` probe for the paused indicator.
#[derive(Resource, Default)]
struct PauseProbe {
    frames: Vec<(usize, usize)>,
}

fn probe_paused(
    mut probe: ResMut<PauseProbe>,
    states: Query<(), Changed<Md3LoadingIndicatorState>>,
    paints: Query<(), (With<Md3FilledPolygonPaint>, Changed<Md3FilledPolygonPaint>)>,
) {
    probe
        .frames
        .push((states.iter().count(), paints.iter().count()));
}

#[test]
fn paused_loading_indicator_marks_nothing_changed() {
    let mut app = test_app_with_raised_clamp();
    app.init_resource::<PauseProbe>();
    app.add_systems(Last, probe_paused);
    let loading = spawn_widget(&mut app, |commands, parent, theme| {
        Md3LoadingIndicator::uncontained()
            .inactive()
            .spawn(commands, parent, theme)
    });
    for _ in 0..4 {
        pump(&mut app, 0.016);
    }
    app.world_mut().resource_mut::<PauseProbe>().frames.clear();
    for _ in 0..4 {
        pump(&mut app, 0.016);
    }
    let frames = app.world().resource::<PauseProbe>().frames.clone();
    assert!(!frames.is_empty(), "probe must run");
    for (frame, counts) in frames.iter().enumerate() {
        assert_eq!(
            *counts,
            (0, 0),
            "paused frame {frame} marked loading components changed"
        );
    }
    let _ = loading;
}

/// Max distance between two sampled outlines (both directions), by
/// point-to-segment distance; sample indices differ between morphs.
fn outline_distance(a: &[bevy::math::Vec2], b: &[bevy::math::Vec2]) -> f32 {
    let directed = |from: &[bevy::math::Vec2], to: &[bevy::math::Vec2]| -> f32 {
        let mut worst = 0.0f32;
        for &point in from {
            let mut best = f32::MAX;
            for i in 0..to.len() {
                let seg_a = to[i];
                let seg_b = to[(i + 1) % to.len()];
                let pa = point - seg_a;
                let ba = seg_b - seg_a;
                let h = (pa.dot(ba) / ba.length_squared()).clamp(0.0, 1.0);
                best = best.min((pa - ba * h).length());
            }
            worst = worst.max(best);
        }
        worst
    };
    directed(a, b).max(directed(b, a))
}

#[test]
fn loading_indicator_no_jump_at_boundary_or_wrap() {
    // Direct state poses either side of the 0.65 s boundary and of the
    // 18.2 s cycle wrap: outline points and rotation (mod 360) move by
    // less than the spring remainder at the boundary (spring(0.65) is
    // 0.9954, so the residual is a fraction of a degree / tenth of a dp).
    let mut state = Md3LoadingIndicator::uncontained().build();
    state.morph_elapsed_secs = LOADING_MORPH_INTERVAL_SECS - 1e-4;
    state.global_elapsed_secs = LOADING_MORPH_INTERVAL_SECS - 1e-4;
    let before = state.filled_paint();
    let before_rot = state.rotation_degrees();
    state.morph_elapsed_secs = LOADING_MORPH_INTERVAL_SECS + 1e-4;
    state.global_elapsed_secs = LOADING_MORPH_INTERVAL_SECS + 1e-4;
    let after = state.filled_paint();
    let max_move = outline_distance(&before.points, &after.points);
    assert!(max_move < 0.3, "outline jump at boundary: {max_move} dp");
    let rot_diff = (before_rot - state.rotation_degrees()).rem_euclid(360.0);
    assert!(
        rot_diff.min(360.0 - rot_diff) < 1.0,
        "rotation jump at boundary"
    );

    state.morph_elapsed_secs = 18.2 - 1e-4;
    state.global_elapsed_secs = 1.0;
    let before = state.filled_paint();
    let before_rot = state.rotation_degrees();
    state.morph_elapsed_secs = 1e-4;
    let after = state.filled_paint();
    let max_move = outline_distance(&before.points, &after.points);
    assert!(max_move < 0.3, "outline jump at wrap: {max_move} dp");
    let rot_diff = (before_rot - state.rotation_degrees()).rem_euclid(360.0);
    assert!(
        rot_diff.min(360.0 - rot_diff) < 1.0,
        "rotation jump at wrap"
    );
}
