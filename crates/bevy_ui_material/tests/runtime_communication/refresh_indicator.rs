use super::common::{
    assert_close, current_theme, pump, px, spawn_widget, test_app_with_raised_clamp,
};

use super::EPS;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;

use bevy::ecs::observer::On;

use bevy::ecs::hierarchy::ChildOf;
use bevy::prelude::{BackgroundColor, Node, Visibility};
use bevy::ui::Overflow;

use bevy_ui_foundation::UiOpacity;

use bevy_ui_material::Md3CircularArcPaint;
use bevy_ui_material::components::communication::refresh::{
    REFRESH_ARROWHEAD_BASE_DP, REFRESH_ARROWHEAD_HEIGHT_DP, refresh_arrowhead_scale,
    refresh_circle_top_dp, refresh_clip_height_dp,
};
use bevy_ui_material::components::communication::{
    Md3RefreshIndicator, Md3RefreshIndicatorState, Md3RefreshPhase, Md3RefreshRequested,
    REFRESH_CIRCULAR_ROTATION_SECS, REFRESH_DISPLACEMENT_DP, REFRESH_DONE_DURATION_SECS,
    REFRESH_DRAG_SIZE_FACTOR_LIMIT, REFRESH_SNAP_DURATION_SECS, REFRESH_SPIN_SPEED_RAD_PER_SEC,
};

use bevy_ui_material::{ElevationLevel, ThemeElevation};

#[test]
fn refresh_arrowhead_growth_and_paint_node() {
    // `Interval(0.1, 0.33)` on the determinate value, full arrowhead radius
    // `2 * strokeWidth = 5 dp` (`progress_indicator.dart:1263,1428-1430`).
    assert_close(REFRESH_ARROWHEAD_BASE_DP, 10.0, EPS, "radial base width");
    assert_close(
        REFRESH_ARROWHEAD_HEIGHT_DP,
        5.0,
        EPS,
        "tangential apex offset",
    );
    assert_close(refresh_arrowhead_scale(0.0), 0.0, EPS, "no arrowhead at 0");
    assert_close(
        refresh_arrowhead_scale(0.1),
        0.0,
        EPS,
        "Interval(0.1, 0.33) start",
    );
    assert_close(
        refresh_arrowhead_scale(0.215),
        0.5,
        EPS,
        "Interval(0.1, 0.33) midpoint",
    );
    assert_close(
        refresh_arrowhead_scale(0.33),
        1.0,
        EPS,
        "fully grown at 0.33",
    );

    // Painted structure: one 17 dp arc node inside the surface, carrying the
    // paint values; no tick or arrowhead child nodes.
    let mut app = test_app_with_raised_clamp();
    let refresh = spawn_widget(&mut app, |commands, parent, theme| {
        Md3RefreshIndicator::new()
            .with_container_extent(400.0)
            .spawn(commands, parent, theme)
    });
    let ring = app
        .world()
        .get::<Children>(refresh)
        .and_then(|children| children.iter().next().copied())
        .expect("refresh ring");
    let ring_node = app.world().entity(ring).get::<Node>().expect("ring node");
    assert_close(px(ring_node.width), 28.0, EPS, "arc node width");
    assert_close(px(ring_node.height), 28.0, EPS, "arc node height");
    assert!(
        app.world()
            .get::<Children>(ring)
            .is_none_or(|c| c.is_empty()),
        "arc and arrowhead are one shader node, not tick/bar children"
    );
    let paint = *app
        .world()
        .entity(ring)
        .get::<Md3CircularArcPaint>()
        .expect("arc paint");
    assert_close(paint.alpha, 0.0, EPS, "arc invisible at rest");
    assert_close(paint.arrowhead_radius_dp, 0.0, EPS, "no arrowhead at rest");

    // Half pull (pos 0.5): the arrowhead is fully grown.
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .set_pull_distance(50.0);
    pump(&mut app, 0.0);
    let paint = *app
        .world()
        .entity(ring)
        .get::<Md3CircularArcPaint>()
        .expect("arc paint");
    assert_close(
        paint.arrowhead_radius_dp,
        5.0,
        EPS,
        "arrowhead radius at half pull",
    );
}

#[test]
fn refresh_circle_top_matches_flutter_clip_formula() {
    // Circle top = edge_offset + (displacement + 49) * pos * 1.5 - 45.
    let top = |pos: f32| refresh_circle_top_dp(40.0, 0.0, pos);
    assert_close(top(0.0), -45.0, EPS, "top at rest position 0");
    assert_close(top(0.25), -11.625, EPS, "top at pos 0.25");
    assert_close(top(0.5), 21.75, EPS, "top at pos 0.5");
    assert_close(top(2.0 / 3.0), 44.0, EPS, "top resting at displacement");
    assert_close(top(1.0), 88.5, EPS, "top armed");
    assert_close(
        refresh_circle_top_dp(40.0, 10.0, 2.0 / 3.0),
        54.0,
        EPS,
        "edge offset 10 at rest",
    );
    assert_close(
        refresh_circle_top_dp(40.0, 10.0, 1.0),
        98.5,
        EPS,
        "edge offset 10 armed",
    );
    assert_close(
        refresh_clip_height_dp(40.0, 0.5),
        66.75,
        EPS,
        "clip box height at pos 0.5",
    );
}

#[test]
fn refresh_arc_paint_at_half_and_full_pull() {
    // Flutter numbers: value = 0.75 * pos, p = 0.5 * Interval(0.1, 0.33)(value),
    // r = c * 666.5 / 2222, head x 1.05, plus PI * TweenSequence(value).
    let mut state = Md3RefreshIndicator::new()
        .with_container_extent(400.0)
        .build();
    state.set_pull_distance(50.0);
    let paint = state.arc_paint();
    assert_close(paint.start_radians, 0.798_010, 0.002, "start at pos 0.5");
    assert_close(paint.sweep_radians, 4.948_008, EPS, "sweep at pos 0.5");
    assert_close(
        paint.arrowhead_radius_dp,
        5.0,
        EPS,
        "arrow radius at pos 0.5",
    );
    assert_close(paint.alpha, 0.75, EPS, "alpha at pos 0.5");
    assert_close(paint.radius_dp, 8.5, EPS, "centreline radius");
    assert_close(paint.stroke_dp, 2.5, EPS, "stroke");
    assert_close(paint.node_size_dp, 28.0, EPS, "arc node size");

    state.set_pull_distance(100.0);
    let paint = state.arc_paint();
    assert_close(paint.start_radians, 3.523_459, 0.002, "start at pos 1");
    assert_close(paint.sweep_radians, 4.948_008, EPS, "sweep at pos 1");
    assert_close(paint.arrowhead_radius_dp, 5.0, EPS, "arrow at pos 1");
    assert_close(paint.alpha, 1.0, EPS, "alpha at pos 1");
}

#[test]
fn refresh_no_jump_between_snap_end_and_first_refresh_frame() {
    // Determinate paint at the resting position (end of the snap)...
    let mut determinate = Md3RefreshIndicator::new()
        .with_container_extent(400.0)
        .build();
    determinate.set_pull_distance(200.0 / 3.0);
    let before = determinate.arc_paint();
    assert_close(before.start_radians, 1.706_493, 0.002, "snap-end start");
    assert_close(before.sweep_radians, 4.948_008, EPS, "snap-end sweep");

    // ...equals the first indeterminate frame: p = 0.5, r = 0.29995.
    let mut state = Md3RefreshIndicator::new()
        .with_container_extent(400.0)
        .build();
    state.set_pull_distance(100.0);
    assert!(state.begin_refresh());
    state.advance(REFRESH_SNAP_DURATION_SECS, false);
    assert_eq!(state.phase, Md3RefreshPhase::Refreshing);
    let after = state.arc_paint();
    assert_close(
        after.start_radians,
        before.start_radians,
        0.002,
        "no start jump",
    );
    assert_close(
        after.sweep_radians,
        before.sweep_radians,
        0.002,
        "no sweep jump",
    );
    assert_close(state.circular_phase, 0.5, EPS, "p continues at 0.5");
    assert_close(
        state.circular_rotation,
        0.299_955,
        0.001,
        "r continues at 0.29995",
    );
    assert_close(
        after.arrowhead_radius_dp,
        0.0,
        EPS,
        "no arrowhead while refreshing",
    );
    assert_close(
        state.arrowhead_scale(),
        0.0,
        EPS,
        "arrow scale 0 refreshing",
    );
}

#[test]
fn refresh_sweep_shrinks_to_zero_and_grows_again() {
    let mut state = Md3RefreshIndicator::new()
        .with_container_extent(400.0)
        .build();
    state.set_pull_distance(100.0);
    assert!(state.begin_refresh());
    state.advance(REFRESH_SNAP_DURATION_SECS, false);
    // 666.5 ms of spin closes the sweep (p wraps to 0).
    state.advance(0.6665, false);
    let closed = state.arc_paint();
    assert!(
        closed.sweep_radians < 0.01,
        "sweep closes near 0: {}",
        closed.sweep_radians
    );
    // A further 333.5 ms (1 s total) opens it again.
    state.advance(0.3335, false);
    let opened = state.arc_paint();
    assert!(
        opened.sweep_radians > 3.0,
        "sweep grows again: {}",
        opened.sweep_radians
    );
    assert_close(
        opened.sweep_radians,
        3.839_823,
        0.01,
        "sweep at 1 s of spin",
    );
    assert_close(
        opened.arrowhead_radius_dp,
        0.0,
        EPS,
        "still no arrowhead while refreshing",
    );
}

#[test]
fn refresh_done_scales_without_fading() {
    let mut state = Md3RefreshIndicator::new()
        .with_container_extent(400.0)
        .build();
    state.set_pull_distance(100.0);
    assert!(state.begin_refresh());
    state.advance(REFRESH_SNAP_DURATION_SECS, false);
    state.finish_refresh();
    state.advance(REFRESH_DONE_DURATION_SECS / 2.0, false);
    assert_close(state.scale_factor, 0.5, EPS, "done midpoint scale");
    assert_close(state.painted_scale_factor(), 0.5, EPS, "painted scale");
    assert_close(state.painted_opacity(), 1.0, EPS, "circle does not fade");
    assert_close(state.arc_alpha(), 1.0, EPS, "arc alpha stays 1 in done");
}

/// Shared setup for the refresh-indicator phase tests below: a spawned
/// indicator in an app, plus cheap tick sequences that rebuild the exact
/// pre-state each later phase used to inherit from the preceding phase.
struct RefreshRig {
    app: bevy::app::App,
    refresh: Entity,
}

impl RefreshRig {
    fn spawn() -> Self {
        let mut app = test_app_with_raised_clamp();
        let refresh = spawn_widget(&mut app, |commands, parent, theme| {
            Md3RefreshIndicator::new()
                .with_container_extent(400.0)
                .spawn(commands, parent, theme)
        });
        Self { app, refresh }
    }

    fn pull(&mut self, distance: f32) {
        self.app
            .world_mut()
            .entity_mut(self.refresh)
            .get_mut::<Md3RefreshIndicatorState>()
            .expect("refresh state")
            .set_pull_distance(distance);
        pump(&mut self.app, 0.0);
    }

    /// Armed pull (100 dp) with the bool result intentionally unchecked:
    /// the `begin_refresh` assertions live in the arming phase test.
    fn begin_refresh(&mut self) {
        self.pull(100.0);
        let _started = self
            .app
            .world_mut()
            .entity_mut(self.refresh)
            .get_mut::<Md3RefreshIndicatorState>()
            .expect("refresh state")
            .begin_refresh();
    }

    /// Refreshing state after the snap phase completes (75 ms + 76 ms).
    fn snap_to_refreshing(&mut self) {
        self.begin_refresh();
        pump(&mut self.app, REFRESH_SNAP_DURATION_SECS / 2.0);
        pump(&mut self.app, REFRESH_SNAP_DURATION_SECS / 2.0 + 0.001);
    }

    /// Refreshing state after 0.5 s of spin.
    fn spin_refreshing(&mut self) {
        self.snap_to_refreshing();
        pump(&mut self.app, 0.5);
    }
}

#[test]
fn refresh_indicator_rest_state_and_half_pull() {
    let RefreshRig { mut app, refresh } = RefreshRig::spawn();
    // `RefreshIndicator` arms after 25 % of the scrollable extent and paints
    // at most `1.5 × displacement` (`refresh_indicator.dart`).
    let state = app
        .world()
        .entity(refresh)
        .get::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .clone();
    assert_close(
        state.displacement_dp,
        REFRESH_DISPLACEMENT_DP,
        EPS,
        "displacement",
    );
    assert_close(state.drag_extent_dp(), 100.0, EPS, "25 % of 400 dp");
    assert!(!state.is_armed());
    assert!(!state.is_refreshing());
    assert_close(state.settle, 0.0, EPS, "rest state");

    let node = app
        .world()
        .entity(refresh)
        .get::<Node>()
        .expect("refresh node")
        .clone();
    assert_close(px(node.width), 41.0, EPS, "refresh surface diameter");
    assert_eq!(
        app.world().entity(refresh).get::<Visibility>(),
        Some(&Visibility::Hidden),
        "the indicator starts above the edge"
    );
    let scheme = current_theme(&app).color_scheme();
    assert_eq!(
        app.world()
            .entity(refresh)
            .get::<BackgroundColor>()
            .map(|color| color.0),
        Some(scheme.surface)
    );
    assert_eq!(
        app.world()
            .entity(refresh)
            .get::<ThemeElevation>()
            .map(|elevation| elevation.dp()),
        Some(2.0),
        "RefreshProgressIndicator elevation is 2 dp"
    );

    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .set_pull_distance(50.0);
    pump(&mut app, 0.0);
    let state = app
        .world()
        .entity(refresh)
        .get::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .clone();
    assert_close(state.pull_progress(), 0.5, EPS, "half of the arm distance");
    assert_close(
        state.position_factor(),
        REFRESH_DRAG_SIZE_FACTOR_LIMIT / 2.0,
        EPS,
        "half travel factor",
    );
    assert!(!state.is_armed());
    // The circle stays opaque; only the arc fades (alpha 0.75 at pos 0.5).
    assert_close(
        app.world()
            .entity(refresh)
            .get::<UiOpacity>()
            .expect("opacity")
            .0,
        1.0,
        EPS,
        "surface stays opaque while pulling",
    );
    assert_close(state.arc_alpha(), 0.75, EPS, "arc alpha at half pull");
    // The clip box (the surface's parent) is (40 + 49) * 0.75 = 66.75 dp
    // high; the circle hangs at its bottom edge, top at 21.75 dp.
    let clip = app
        .world()
        .entity(refresh)
        .get::<ChildOf>()
        .expect("clip parent")
        .parent();
    let clip_node = app.world().entity(clip).get::<Node>().expect("clip node");
    assert_close(px(clip_node.height), 66.75, EPS, "clip height at half pull");
    assert_close(px(clip_node.top), 0.0, EPS, "clip top at the edge offset");
    assert_eq!(
        clip_node.overflow,
        Overflow::clip(),
        "clip box clips content"
    );
    assert_close(
        refresh_circle_top_dp(40.0, 0.0, 0.5),
        px(clip_node.height) - 45.0,
        EPS,
        "circle top hangs 45 dp above the clip bottom",
    );
    assert_eq!(
        app.world().entity(refresh).get::<Visibility>(),
        Some(&Visibility::Inherited),
        "a pulled indicator is painted"
    );
}

#[test]
fn refresh_indicator_arms_at_full_pull_and_begins_refresh() {
    let RefreshRig { mut app, refresh } = RefreshRig::spawn();
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .set_pull_distance(100.0);
    pump(&mut app, 0.0);
    let state = app
        .world()
        .entity(refresh)
        .get::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .clone();
    assert!(state.is_armed());
    assert_close(state.position_factor(), 1.5, EPS, "max travel factor");

    let started = app
        .world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .begin_refresh();
    assert!(started, "the armed pull starts a refresh");
    assert!(
        app.world()
            .entity(refresh)
            .get::<Md3RefreshIndicatorState>()
            .expect("refresh state")
            .is_refreshing()
    );
    assert!(
        !app.world_mut()
            .entity_mut(refresh)
            .get_mut::<Md3RefreshIndicatorState>()
            .expect("refresh state")
            .begin_refresh(),
        "a refresh starts only once per pull"
    );
}

#[test]
fn refresh_indicator_snap_phase_reaches_resting_factor() {
    let mut rig = RefreshRig::spawn();
    rig.begin_refresh();
    let RefreshRig { mut app, refresh } = rig;
    // Snap phase (`_kIndicatorSnapDuration = 150 ms`): the position
    // controller animates from the armed value 1.0 to 1/1.5, so the painted
    // factor moves 1.5 -> 1.0 and the ring does not spin yet.
    let snapped = app
        .world()
        .entity(refresh)
        .get::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .clone();
    assert_eq!(
        snapped.phase,
        Md3RefreshPhase::Snap,
        "begin_refresh enters snap"
    );
    assert_close(
        snapped.position_factor(),
        1.5,
        EPS,
        "snap starts at the overshoot factor",
    );
    pump(&mut app, REFRESH_SNAP_DURATION_SECS / 2.0);
    let snapped = app
        .world()
        .entity(refresh)
        .get::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .clone();
    assert_eq!(
        snapped.phase,
        Md3RefreshPhase::Snap,
        "still snapping at 75 ms"
    );
    assert_close(
        snapped.position_factor(),
        1.25,
        0.005,
        "snap midpoint factor (lerp 1.5 -> 1.0)",
    );
    // The determinate phases already seed the revolution phase r = 0.29995.
    assert_close(
        snapped.spin_radians,
        1.884_864,
        0.01,
        "revolution phase seeded during snap",
    );
    assert_close(
        snapped.circular_phase,
        0.5,
        EPS,
        "sweep phase seeded at 0.5",
    );
    // +1 ms overshoot so the completion branch is not float-boundary sensitive.
    pump(&mut app, REFRESH_SNAP_DURATION_SECS / 2.0 + 0.001);
    let state = app
        .world()
        .entity(refresh)
        .get::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .clone();
    assert_eq!(
        state.phase,
        Md3RefreshPhase::Refreshing,
        "snap completes at 150 ms"
    );
    assert_close(
        state.position_factor(),
        1.0,
        EPS,
        "resting at the displacement",
    );
    assert_close(
        REFRESH_SPIN_SPEED_RAD_PER_SEC * REFRESH_CIRCULAR_ROTATION_SECS,
        std::f32::consts::TAU,
        EPS,
        "one revolution per 2222 ms circular period",
    );
}

#[test]
fn refresh_indicator_spins_while_refreshing() {
    let mut fixture = RefreshRig::spawn();
    fixture.snap_to_refreshing();
    let RefreshRig { mut app, refresh } = fixture;
    pump(&mut app, 0.5);
    let state = app
        .world()
        .entity(refresh)
        .get::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .clone();
    assert!(state.spin_radians > 0.0, "the ring spins while refreshing");
    // Phases continue from the snap seed (666.5 ms): after 0.5 s the total
    // is 1166.5 ms, so p = 1166.5 / 1333 and r = 1166.5 / 2222.
    assert_close(
        state.spin_radians,
        3.298_531,
        0.005,
        "revolution angle at 0.5 s",
    );
    assert_close(
        state.circular_rotation,
        0.524_977,
        0.005,
        "revolution phase after snap + 0.5 s",
    );
    assert_close(
        state.circular_phase,
        0.875_094,
        0.005,
        "sweep phase after snap + 0.5 s",
    );
    let ring = app
        .world()
        .get::<Children>(refresh)
        .and_then(|children| children.iter().next().copied())
        .expect("refresh ring");
    let paint = *app
        .world()
        .entity(ring)
        .get::<Md3CircularArcPaint>()
        .expect("arc paint");
    assert_close(paint.start_radians, 1.947_6, 0.01, "painted start at 0.5 s");
    assert_close(
        paint.sweep_radians,
        0.426_770,
        0.01,
        "painted sweep at 0.5 s",
    );
    assert_close(
        paint.arrowhead_radius_dp,
        0.0,
        EPS,
        "no arrowhead while refreshing",
    );
}

#[test]
fn refresh_indicator_done_phase_preserves_spin_and_settles() {
    let mut rig = RefreshRig::spawn();
    rig.spin_refreshing();
    let RefreshRig { mut app, refresh } = rig;
    let state = app
        .world()
        .entity(refresh)
        .get::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .clone();
    let angle_at_finish = state.spin_radians;
    assert!(angle_at_finish > 0.0, "ring has an angle to preserve");
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .finish_refresh();
    // Done phase (200 ms): scale+fade out while the ring keeps turning from
    // its current angle — it must not snap to zero.
    pump(&mut app, REFRESH_DONE_DURATION_SECS / 2.0);
    let done = app
        .world()
        .entity(refresh)
        .get::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .clone();
    assert_eq!(
        done.phase,
        Md3RefreshPhase::Done,
        "finish enters the done phase"
    );
    assert_close(
        done.scale_factor,
        0.5,
        EPS,
        "done scale at the 100 ms midpoint",
    );
    assert_close(
        done.painted_opacity(),
        1.0,
        EPS,
        "done scales without fading",
    );
    assert_close(
        done.spin_radians,
        0.1f32.mul_add(REFRESH_SPIN_SPEED_RAD_PER_SEC, angle_at_finish),
        0.005,
        "spin continues through done (angle preserved, not reset)",
    );
    assert!(
        done.spin_radians > angle_at_finish,
        "angle at finish+100 ms exceeds the angle at finish: {} > {}",
        done.spin_radians,
        angle_at_finish
    );
    pump(&mut app, REFRESH_DONE_DURATION_SECS / 2.0 + 0.001);
    let state = app
        .world()
        .entity(refresh)
        .get::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .clone();
    assert!(!state.is_refreshing());
    assert_eq!(state.phase, Md3RefreshPhase::Idle, "done completes to idle");
    assert_close(state.settle, 0.0, EPS, "the surface settles back");
    assert!(
        state.spin_radians > 0.0,
        "the angle survives the done phase"
    );
    assert_eq!(
        app.world().entity(refresh).get::<Visibility>(),
        Some(&Visibility::Hidden),
        "the settled surface is hidden"
    );
}

#[test]
fn refresh_indicator_no_spinner_paints_no_ring() {
    // `RefreshIndicator.noSpinner` keeps the state machine but paints no ring.
    let mut no_spinner_app = test_app_with_raised_clamp();
    let no_spinner = spawn_widget(&mut no_spinner_app, |commands, parent, theme| {
        Md3RefreshIndicator::no_spinner()
            .with_container_extent(400.0)
            .spawn(commands, parent, theme)
    });
    assert!(
        !no_spinner_app
            .world()
            .entity(no_spinner)
            .get::<Md3RefreshIndicatorState>()
            .expect("refresh state")
            .has_spinner()
    );
    assert!(
        no_spinner_app.world().get::<Children>(no_spinner).is_none(),
        "noSpinner paints no ring"
    );
}

#[test]
fn refresh_reduced_motion_snaps_snap_and_settle_and_freezes_spin() {
    // Direct state machine: Reduced Motion must freeze the spin *and* snap
    // the transitions instantly (previously the settle still animated).
    let mut state = Md3RefreshIndicator::new()
        .with_container_extent(400.0)
        .build();
    state.set_pull_distance(100.0);
    assert!(state.begin_refresh());
    assert_eq!(state.phase, Md3RefreshPhase::Snap);
    state.advance(0.001, true);
    assert_eq!(
        state.phase,
        Md3RefreshPhase::Refreshing,
        "snap completes instantly under Reduced Motion"
    );
    assert_close(
        state.position_factor(),
        1.0,
        EPS,
        "resting after the RM snap",
    );
    // Frozen at the seeded phase (p = 0.5, fully visible arc), not at 0.
    assert_close(state.circular_phase, 0.5, EPS, "RM arc fully visible");
    assert_close(
        state.spin_radians,
        1.884_864,
        0.01,
        "phase frozen at the seed",
    );
    assert_close(
        state.arc_paint().sweep_radians,
        4.948_008,
        EPS,
        "RM sweep is the full arc",
    );
    state.advance(1.0, true);
    assert_close(
        state.spin_radians,
        1.884_864,
        0.01,
        "spin stays frozen under Reduced Motion",
    );
    state.finish_refresh();
    assert_eq!(state.phase, Md3RefreshPhase::Done);
    state.advance(0.001, true);
    assert_eq!(state.phase, Md3RefreshPhase::Idle, "done snaps to idle");
    assert_close(
        state.settle,
        0.0,
        EPS,
        "settle snaps to zero under Reduced Motion",
    );
    assert_close(state.scale_factor, 0.0, EPS, "done scale snaps to zero");

    // A cancelled pull also settles instantly under Reduced Motion.
    let mut cancelled = Md3RefreshIndicator::new()
        .with_container_extent(400.0)
        .build();
    cancelled.set_pull_distance(50.0);
    assert!(cancelled.cancel_pull());
    cancelled.advance(0.001, true);
    assert_eq!(cancelled.phase, Md3RefreshPhase::Idle);
    assert_close(
        cancelled.settle,
        0.0,
        EPS,
        "cancel settle snaps under Reduced Motion",
    );
}

#[test]
fn refresh_cancel_animates_position_to_zero_over_200ms() {
    let mut state = Md3RefreshIndicator::new()
        .with_container_extent(400.0)
        .build();
    state.set_pull_distance(100.0);
    assert!(state.is_armed());
    // Releasing an armed pull without finishing cancels it (Flutter's
    // `canceled` status): position drains 1.5 -> 0 over 200 ms.
    assert!(state.cancel_pull());
    assert_eq!(state.phase, Md3RefreshPhase::Cancelled);
    state.advance(0.1, false);
    assert_close(
        state.position_factor(),
        0.75,
        0.005,
        "cancel midpoint factor (half of 1.5)",
    );
    assert_close(state.settle, 0.5, EPS, "cancel midpoint settle");
    state.advance(0.1, false);
    assert_eq!(state.phase, Md3RefreshPhase::Idle);
    assert_close(state.position_factor(), 0.0, EPS, "cancelled to rest");
    assert!(!state.is_painted());
    assert!(!state.cancel_pull(), "nothing left to cancel at rest");
}

// ---------------------------------------------------------------------------
// Reconciliation T023: refresh, banner, tooltip, badge, avatar, progress
// ---------------------------------------------------------------------------

#[test]
fn refresh_request_emits_entity_event_once_per_pull() {
    let mut app = test_app_with_raised_clamp();
    let refresh = spawn_widget(&mut app, |commands, parent, theme| {
        Md3RefreshIndicator::new()
            .with_container_extent(400.0)
            .spawn(commands, parent, theme)
    });
    let requests = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&requests);
    app.world_mut()
        .entity_mut(refresh)
        .observe(move |_: On<Md3RefreshRequested>| {
            sink.fetch_add(1, Ordering::SeqCst);
        });

    // Pulling past the arm threshold does not request a refresh by itself.
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .set_pull_distance(100.0);
    pump(&mut app, 0.0);
    assert_eq!(requests.load(Ordering::SeqCst), 0);

    // `RefreshIndicator.onRefresh` runs once when the armed pull starts.
    assert!(
        app.world_mut()
            .entity_mut(refresh)
            .get_mut::<Md3RefreshIndicatorState>()
            .expect("refresh state")
            .begin_refresh()
    );
    pump(&mut app, 0.0);
    assert_eq!(requests.load(Ordering::SeqCst), 1, "onRefresh fires once");

    // The indicator stays refreshing; no duplicate request is emitted.
    pump(&mut app, 0.1);
    assert_eq!(requests.load(Ordering::SeqCst), 1);

    // Finishing the refresh re-arms the transition for the next pull.
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .finish_refresh();
    pump(&mut app, 0.0);
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .set_pull_distance(100.0);
    assert!(
        app.world_mut()
            .entity_mut(refresh)
            .get_mut::<Md3RefreshIndicatorState>()
            .expect("refresh state")
            .begin_refresh()
    );
    pump(&mut app, 0.0);
    assert_eq!(requests.load(Ordering::SeqCst), 2);
}

#[test]
fn refresh_indicator_elevation_override_applies() {
    let mut app = test_app_with_raised_clamp();
    let refresh = spawn_widget(&mut app, |commands, parent, theme| {
        Md3RefreshIndicator::new()
            .with_elevation(ElevationLevel::Level4)
            .spawn(commands, parent, theme)
    });
    assert_eq!(
        app.world()
            .entity(refresh)
            .get::<ThemeElevation>()
            .map(|elevation| elevation.level),
        Some(ElevationLevel::Level4),
        "RefreshProgressIndicator.elevation is configurable"
    );
}
