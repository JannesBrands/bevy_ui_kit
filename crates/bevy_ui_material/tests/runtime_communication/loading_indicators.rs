use super::common::{
    assert_close, current_theme, loading_state, pump, px, spawn_widget, test_app_with_raised_clamp,
};

use super::{EPS, visible_arc_ticks};

use bevy::app::App;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};

use bevy::prelude::{BackgroundColor, Node, Val, Visibility};

use bevy::ui::UiTransform;

use bevy_ui_material::components::communication::{
    LOADING_ORB_ROTATION_PERIOD_SECS, LOADING_ORB_ROTATION_SPEED_RAD_PER_SEC, LOADING_SHAPE_CYCLE,
    Md3LoadingIndicator, Md3LoadingIndicatorState, REFRESH_CIRCULAR_ROTATION_SECS,
};

use bevy_ui_material::{EasingToken, Md3Theme, MorphShapeId, SemanticToken, ThemeBackgroundColor};

/// Loading ticks during a settled `Clover4Leaf` morph follow the curve:
/// their rotations deviate from the circle tangent on the steep slopes and
/// every tick width covers the distance to its nearest neighbour centre.
#[test]
fn loading_indicator_morph_ticks_follow_clover_curve_without_gaps() {
    let mut app = test_app_with_raised_clamp();
    let loading = spawn_widget(&mut app, |commands, parent, theme| {
        Md3LoadingIndicator::uncontained().spawn(commands, parent, theme)
    });
    app.world_mut()
        .entity_mut(loading)
        .get_mut::<Md3LoadingIndicatorState>()
        .expect("loading state")
        .morph = bevy_ui_material::Md3ShapeMorphState {
        from_shape: MorphShapeId::Circle,
        to_shape: MorphShapeId::Clover4Leaf,
        progress: 1.0,
        ..Default::default()
    };
    pump(&mut app, 0.0);

    let orb = *app
        .world()
        .get::<Children>(loading)
        .expect("orb child")
        .first()
        .expect("orb entity");
    let ticks: Vec<Entity> = app
        .world()
        .get::<Children>(orb)
        .expect("tick children")
        .iter()
        .copied()
        .collect();
    assert_eq!(ticks.len(), 48, "loading arc tick count");

    let centre = bevy_ui_material::components::communication::indicators::LOADING_ORB_SIZE_DP * 0.5;
    let mut centres: Vec<(f32, f32, f32, f32)> = Vec::new();
    for tick in &ticks {
        let node = app.world().get::<Node>(*tick).expect("tick node");
        let width = px(node.width);
        let height = px(node.height);
        let rotation = app
            .world()
            .get::<UiTransform>(*tick)
            .expect("tick transform")
            .rotation
            .as_radians();
        centres.push((
            width.mul_add(0.5, px(node.left)),
            height.mul_add(0.5, px(node.top)),
            width,
            rotation,
        ));
    }
    let mut max_deviation = 0.0_f32;
    for (i, (x, y, width, rotation)) in centres.iter().enumerate() {
        let nearest = centres
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, (ox, oy, _, _))| (x - ox).hypot(y - oy))
            .fold(f32::MAX, f32::min);
        assert!(
            *width >= nearest - 1e-3,
            "tick {i}: width {width} < nearest centre distance {nearest} (gap in morph stroke)"
        );
        // Clockwise angle of the centre from the top of the orb.
        let angle = (x - centre).atan2(-(y - centre));
        let deviation = (rotation - angle).abs();
        let deviation = deviation.min(std::f32::consts::TAU - deviation);
        max_deviation = max_deviation.max(deviation);
    }
    assert!(
        max_deviation > 0.15,
        "clover morph ticks align to the curve tangent, max deviation {max_deviation}"
    );
}

/// Reads the accumulated rotation of the ring below a loading indicator.
fn loading_orb_angle(app: &mut App, loading: Entity) -> f32 {
    let world = app.world_mut();
    let mut query = world.query::<(&ChildOf, &UiTransform)>();
    query
        .iter(world)
        .find_map(|(child_of, transform)| (child_of.0 == loading).then_some(transform.rotation))
        .expect("loading orb transform")
        .as_radians()
}

#[test]
fn loading_indicator_cycles_shapes_with_time() {
    let mut app = test_app_with_raised_clamp();
    let loading = spawn_widget(&mut app, |commands, parent, theme| {
        Md3LoadingIndicator::uncontained().spawn(commands, parent, theme)
    });

    // M3 Expressive loading indicator: the shape morphs through a shape cycle.
    // Source: `LOADING_SHAPE_CYCLE` (`indicators.rs:80-84`) and
    // `Md3LoadingIndicatorState::advance` (`indicators.rs:934-956`).
    let state = loading_state(&app, loading);
    assert!(!state.is_contained());
    assert!(state.is_active());
    assert_eq!(state.shape_index, 1);
    assert_eq!(state.morph.from_shape, MorphShapeId::Circle);
    assert_eq!(state.morph.to_shape, LOADING_SHAPE_CYCLE[1]);
    assert_close(state.morph.progress, 0.0, EPS, "morph starts at zero");
    assert_close(
        loading_orb_angle(&mut app, loading),
        0.0,
        EPS,
        "the painted orb starts unrotated",
    );

    // A morph takes 0.45 s (`SHAPE_MORPH_DURATION_SECS` in
    // `src/effects/shape_morph.rs:35`). After 0.2 s it is still morphing.
    pump(&mut app, 0.2);
    let state = loading_state(&app, loading);
    assert!(!state.morph.is_complete());
    assert_close(
        state.morph.progress,
        0.2 / 0.45,
        EPS,
        "morph progress at 0.2 s",
    );
    assert_eq!(state.shape_index, 1, "no retarget before completion");
    // The orb spins at `LOADING_ORB_ROTATION_SPEED_RAD_PER_SEC` (one revolution
    // per 2222 ms circular period). The morph contributes no rotation offset
    // or scale pulse: the arc keeps constant diameter/stroke and only its
    // corner radius suggests the shape change (see `loading_morph_visual`).
    let spun = loading_orb_angle(&mut app, loading);
    assert!(
        0.2f32
            .mul_add(-LOADING_ORB_ROTATION_SPEED_RAD_PER_SEC, spun)
            .abs()
            < 0.02,
        "orb rotation follows spin only, got {spun}"
    );
    assert!(spun < std::f32::consts::FRAC_PI_2, "rotation stays bounded");

    // One frame past the morph duration retargets to the next cycle entry.
    pump(&mut app, 0.3);
    let state = loading_state(&app, loading);
    assert_close(state.morph.progress, 0.0, EPS, "retarget resets progress");
    assert_eq!(state.shape_index, 2);
    assert_eq!(state.morph.from_shape, LOADING_SHAPE_CYCLE[1]);
    assert_eq!(state.morph.to_shape, LOADING_SHAPE_CYCLE[2]);

    // The cycle wraps through every entry and back to the start.
    pump(&mut app, 0.5);
    let state = loading_state(&app, loading);
    assert_eq!(state.shape_index, 0, "third cycle entry wraps");
    assert_eq!(state.morph.from_shape, LOADING_SHAPE_CYCLE[2]);
    assert_eq!(state.morph.to_shape, LOADING_SHAPE_CYCLE[0]);

    pump(&mut app, 0.5);
    let state = loading_state(&app, loading);
    assert_eq!(state.shape_index, 1, "cycle returns to the start");
    assert_eq!(state.morph.from_shape, LOADING_SHAPE_CYCLE[0]);
    assert_eq!(state.morph.to_shape, LOADING_SHAPE_CYCLE[1]);
}

/// Returns the painted orb container below a loading indicator.
fn loading_orb(app: &App, loading: Entity) -> Entity {
    app.world()
        .get::<Children>(loading)
        .and_then(|children| children.iter().next().copied())
        .expect("loading orb")
}

#[test]
fn loading_indicator_ticks_paint_first_frame_and_morph_outline() {
    // Spawn-time visibility (mirrors the circular indeterminate fix): the
    // ticks spawn inside the 298° window, so the first frame is never blank
    // and the 62° bottom gap is exact — no border-ring corner bleed.
    let mut app = test_app_with_raised_clamp();
    let loading = spawn_widget(&mut app, |commands, parent, theme| {
        Md3LoadingIndicator::uncontained().spawn(commands, parent, theme)
    });
    let orb = loading_orb(&app, loading);
    assert_eq!(
        visible_arc_ticks(&app, orb),
        40,
        "298° of 48 ticks are visible at spawn"
    );
    let ticks = app
        .world()
        .get::<Children>(orb)
        .expect("orb ticks")
        .iter()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(ticks.len(), 48, "one tick per step around the orb");
    assert_eq!(
        app.world().get::<Visibility>(ticks[0]),
        Some(&Visibility::Inherited),
        "the top tick paints"
    );
    assert_eq!(
        app.world().get::<Visibility>(ticks[24]),
        Some(&Visibility::Hidden),
        "the bottom tick sits in the open gap"
    );
    // Tick 0 (top) spawns on the plain circle: centreline 12.25 dp on a
    // 28 dp orb leaves its top edge at 14 - 12.25 - 3.5/2 = 0.
    let top_tick = app
        .world()
        .entity(ticks[0])
        .get::<Node>()
        .expect("tick node");
    assert_close(px(top_tick.top), 0.0, EPS, "spawn tick on the circle");
    assert_close(
        px(top_tick.height),
        3.5,
        EPS,
        "tick height is the orb stroke",
    );

    // Half-way through the 450 ms morph (progress 0.5, Standard eased to
    // ~0.878) the outline follows the cookie lobes: at the top the radius
    // factor is (0.68 + 0.045) / 0.70, so tick 0 moves out to ~12.63 dp.
    pump(&mut app, 0.225);
    let top_tick = app
        .world()
        .entity(ticks[0])
        .get::<Node>()
        .expect("tick node");
    assert_close(
        px(top_tick.top),
        -0.384,
        0.05,
        "morph midpoint pushes the top tick onto the cookie outline",
    );
    assert_eq!(
        visible_arc_ticks(&app, orb),
        40,
        "the morph does not change the 298° window"
    );

    // Reduced Motion freezes the plain-circle specimen from spawn on.
    let mut reduced_app = test_app_with_raised_clamp();
    reduced_app
        .world_mut()
        .resource_mut::<Md3Theme>()
        .reduced_motion = true;
    let reduced = spawn_widget(&mut reduced_app, |commands, parent, theme| {
        Md3LoadingIndicator::uncontained().spawn(commands, parent, theme)
    });
    let reduced_orb = loading_orb(&reduced_app, reduced);
    assert_eq!(visible_arc_ticks(&reduced_app, reduced_orb), 40);
    pump(&mut reduced_app, 1.0);
    let reduced_ticks = reduced_app
        .world()
        .get::<Children>(reduced_orb)
        .expect("orb ticks")
        .iter()
        .copied()
        .collect::<Vec<_>>();
    let top_tick = reduced_app
        .world()
        .entity(reduced_ticks[0])
        .get::<Node>()
        .expect("tick node");
    assert_close(
        px(top_tick.top),
        0.0,
        EPS,
        "Reduced Motion keeps every tick on the circle",
    );
}

#[test]
fn expressive_loader_rotation_and_shader_progress_are_unified() {
    // T072: the orb rotation aligns to the circular indeterminate revolution
    // (2222 ms) instead of the invented 2.5 rad/s, and the shader uniform
    // progress uses the same Standard easing as the painted fallback.
    assert_close(
        LOADING_ORB_ROTATION_PERIOD_SECS,
        REFRESH_CIRCULAR_ROTATION_SECS,
        0.001,
        "orb period is the 2222 ms circular revolution",
    );
    assert_close(
        LOADING_ORB_ROTATION_SPEED_RAD_PER_SEC * LOADING_ORB_ROTATION_PERIOD_SECS,
        std::f32::consts::TAU,
        0.001,
        "one orb revolution per period",
    );

    let mut state = Md3LoadingIndicator::uncontained().build();
    state.morph.progress = 0.5;
    // Standard(0.5) ~ 0.878, far from the linear 0.5 the shader used to run.
    assert_close(
        state.eased_morph_progress(),
        0.8778,
        0.005,
        "fallback eased progress at the morph midpoint",
    );
    assert_close(
        state.shader_uniform_progress(),
        state.eased_morph_progress(),
        EPS,
        "shader uniform progress matches the fallback easing",
    );
    assert_close(
        state.shader_uniform_progress(),
        EasingToken::Standard.sample(0.5),
        EPS,
        "shader progress is Standard-sampled",
    );
    state.morph.progress = 0.25;
    assert_close(
        state.shader_uniform_progress(),
        0.6072,
        0.005,
        "Standard(0.25) shader progress",
    );
    assert_close(
        state.shader_uniform_progress(),
        EasingToken::Standard.sample(0.25),
        EPS,
        "shader and fallback agree at a quarter morph",
    );
}

#[test]
fn inactive_and_reduced_motion_loading_indicator_rests() {
    // `inactive()` pauses the animation entirely (`indicators.rs:938-941`).
    let mut paused_app = test_app_with_raised_clamp();
    let paused = spawn_widget(&mut paused_app, |commands, parent, theme| {
        Md3LoadingIndicator::contained()
            .inactive()
            .spawn(commands, parent, theme)
    });
    pump(&mut paused_app, 2.0);
    let state = loading_state(&paused_app, paused);
    assert!(!state.is_active());
    assert_close(
        state.morph.progress,
        0.0,
        EPS,
        "inactive morph does not move",
    );
    assert_eq!(state.shape_index, 1);
    assert_close(
        loading_orb_angle(&mut paused_app, paused),
        0.0,
        EPS,
        "an inactive orb does not rotate",
    );

    // Reduced motion settles on the target shape instead of rotating
    // (`indicators.rs:942-945`): a rest state without an endless animation.
    let mut reduced_app = test_app_with_raised_clamp();
    reduced_app
        .world_mut()
        .resource_mut::<Md3Theme>()
        .reduced_motion = true;
    let reduced = spawn_widget(&mut reduced_app, |commands, parent, theme| {
        Md3LoadingIndicator::contained().spawn(commands, parent, theme)
    });
    pump(&mut reduced_app, 0.5);
    let state = loading_state(&reduced_app, reduced);
    assert_close(state.morph.progress, 1.0, EPS, "settled morph");
    assert!(state.morph.is_complete());
    assert_eq!(
        state.shape_index, 1,
        "no shape rotation under reduced motion"
    );

    pump(&mut reduced_app, 5.0);
    let state = loading_state(&reduced_app, reduced);
    assert_close(state.morph.progress, 1.0, EPS, "stays settled");
    assert_eq!(state.shape_index, 1, "stays on one shape");
    assert_close(
        loading_orb_angle(&mut reduced_app, reduced),
        0.0,
        EPS,
        "Reduced Motion freezes the orb at the rest angle",
    );

    // Leaving Reduced Motion resumes the cycle. Since the settled morph is
    // already complete, the first normal frame retargets and restarts at
    // progress 0 (observable jump; recorded in the findings file).
    reduced_app
        .world_mut()
        .resource_mut::<Md3Theme>()
        .reduced_motion = false;
    pump(&mut reduced_app, 1.0 / 60.0);
    let state = loading_state(&reduced_app, reduced);
    assert_eq!(state.shape_index, 2);
    assert_close(state.morph.progress, 0.0, EPS, "restarted morph");

    // Spawn geometry: 48 dp container, 28 dp ring with a 4 dp stroke.
    let node = reduced_app
        .world()
        .entity(reduced)
        .get::<Node>()
        .expect("loading container");
    assert_close(px(node.width), 48.0, EPS, "container width");
    assert_close(px(node.height), 48.0, EPS, "container height");
    assert_eq!(node.border_radius.top_left.x, Val::Px(24.0));
    let scheme = current_theme(&reduced_app).color_scheme();
    assert_eq!(
        reduced_app
            .world()
            .entity(reduced)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(scheme.primary_container),
        "contained variant uses the primary container"
    );
    // The orb arc is tick children now (not a themed border ring): the ticks
    // carry the content role as a background token.
    let orb = reduced_app
        .world()
        .get::<Children>(reduced)
        .and_then(|children| children.iter().next().copied())
        .expect("loading orb");
    let orb_token = {
        let world = reduced_app.world_mut();
        let mut query = world.query::<(&ChildOf, &ThemeBackgroundColor)>();
        query
            .iter(world)
            .find_map(|(child_of, token)| (child_of.0 == orb).then_some(token.0))
            .expect("loading arc tick token")
    };
    assert_eq!(
        orb_token,
        SemanticToken::OnPrimaryContainer,
        "contained indicator content uses onPrimaryContainer"
    );
}

// ---------------------------------------------------------------------------
// Snackbar
// ---------------------------------------------------------------------------
