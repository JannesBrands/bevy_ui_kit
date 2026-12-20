use super::common::{
    assert_close, current_theme, pump, px, spawn_widget, test_app_with_raised_clamp,
};

use super::{EPS, visible_arc_ticks};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;

use bevy::ecs::observer::On;

use bevy::prelude::{BackgroundColor, Node, Visibility};

use bevy::ui::UiTransform;

use bevy_ui_foundation::UiOpacity;

use bevy_ui_material::components::communication::refresh::{
    REFRESH_ARROWHEAD_BASE_DP, REFRESH_ARROWHEAD_HEIGHT_DP, refresh_arrowhead_bars,
    refresh_arrowhead_points, refresh_arrowhead_scale,
};
use bevy_ui_material::components::communication::{
    Md3RefreshArrowNode, Md3RefreshIndicator, Md3RefreshIndicatorState, Md3RefreshPhase,
    Md3RefreshRequested, REFRESH_CIRCULAR_ROTATION_SECS, REFRESH_DISPLACEMENT_DP,
    REFRESH_DONE_DURATION_SECS, REFRESH_DRAG_SIZE_FACTOR_LIMIT, REFRESH_SNAP_DURATION_SECS,
    REFRESH_SPIN_SPEED_RAD_PER_SEC,
};

use bevy_ui_material::{ElevationLevel, ThemeElevation};

#[test]
fn refresh_arrowhead_is_triangle_at_arc_leading_end() {
    // Pure geometry, mirroring `_RefreshProgressIndicatorPainter.paintArrowhead`
    // (`progress_indicator.dart:1252-1278`): arrowheadRadius = 2 * strokeWidth
    // * arrowheadScale = 5 dp, radial base 2 * arrowheadRadius, apex one
    // arrowheadRadius tangentially past the arc end. No rear vertex — the
    // former paint was a 7 dp square node rotated 45°.
    assert_close(REFRESH_ARROWHEAD_BASE_DP, 10.0, EPS, "radial base width");
    assert_close(
        REFRESH_ARROWHEAD_HEIGHT_DP,
        5.0,
        EPS,
        "tangential apex offset",
    );
    assert_close(
        refresh_arrowhead_scale(0.0),
        0.0,
        EPS,
        "no arrowhead at rest",
    );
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
    assert_close(
        refresh_arrowhead_scale(0.6),
        1.0,
        EPS,
        "pulled specimen stays grown",
    );
    for (index, (offset, length)) in refresh_arrowhead_bars().into_iter().enumerate() {
        assert_close(
            offset,
            index as f32,
            1e-6,
            "bar tangential offset from the base",
        );
        assert_close(
            length,
            2.0f32.mul_add(-(index as f32), 9.0),
            1e-6,
            "filled bars narrow from base (9 dp) to apex (1 dp)",
        );
    }
    // Ring-local triangle at the 59° leading end on a 24 dp ring.
    let end_angle = std::f32::consts::FRAC_PI_2 - 0.541;
    let [inner, outer, apex] = refresh_arrowhead_points(24.0, end_angle, 1.0);
    assert_close(inner.0, 14.961, 0.01, "inner base corner x");
    assert_close(inner.1, 16.929, 0.01, "inner base corner y");
    assert_close(outer.0, 20.110, 0.01, "outer base corner x");
    assert_close(outer.1, 25.501, 0.01, "outer base corner y");
    assert_close(apex.0, 13.250, 0.01, "apex x");
    assert_close(apex.1, 23.790, 0.01, "apex y");
    for point in refresh_arrowhead_points(24.0, end_angle, 0.0) {
        assert!(
            point.0.is_finite() && point.1.is_finite(),
            "zero scale keeps every point finite: {point:?}"
        );
    }

    // Painted structure: 48 ring ticks with the 270° window visible (36),
    // and a 10 × 10 dp arrowhead container (not the 7 dp square) rotated to
    // the clockwise tangent at the leading end.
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
    assert_eq!(visible_arc_ticks(&app, ring), 36, "270° of 48 ticks");
    let arrow = {
        let world = app.world_mut();
        let mut query =
            world.query_filtered::<Entity, bevy::ecs::query::With<Md3RefreshArrowNode>>();
        query.iter(world).next().expect("refresh arrowhead")
    };
    let arrow_node = app.world().entity(arrow).get::<Node>().expect("arrow node");
    assert_close(px(arrow_node.width), 10.0, EPS, "arrowhead container width");
    assert_close(
        px(arrow_node.height),
        10.0,
        EPS,
        "arrowhead container height",
    );
    let arrow_transform = app
        .world()
        .entity(arrow)
        .get::<UiTransform>()
        .expect("arrow transform");
    assert_close(
        arrow_transform.rotation.as_radians(),
        2.601,
        0.01,
        "apex points along the clockwise tangent (59° + 90°)",
    );
    assert_close(
        arrow_transform.scale.x,
        0.0,
        EPS,
        "arrowhead scale is 0 at rest (Interval growth)",
    );
    let bars = app
        .world()
        .get::<Children>(arrow)
        .expect("arrowhead bars")
        .iter()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(bars.len(), 5, "five filled triangle bars");
    let first = app.world().entity(bars[0]).get::<Node>().expect("bar node");
    assert_close(
        px(first.left),
        5.0,
        EPS,
        "base bar starts on the centreline",
    );
    assert_close(
        px(first.top),
        0.5,
        EPS,
        "base bar is centred on the centreline",
    );
    assert_close(px(first.width), 1.0, EPS, "bar tangential thickness");
    assert_close(px(first.height), 9.0, EPS, "base bar radial length");
    let last = app.world().entity(bars[4]).get::<Node>().expect("bar node");
    assert_close(px(last.left), 9.0, EPS, "apex bar at the triangle tip");
    assert_close(px(last.height), 1.0, EPS, "apex bar shrinks to the tip");

    // A held pull at the Interval midpoint grows the painted triangle to 0.5.
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<Md3RefreshIndicatorState>()
        .expect("refresh state")
        .set_pull_distance(21.5);
    pump(&mut app, 0.0);
    let arrow_transform = app
        .world()
        .entity(arrow)
        .get::<UiTransform>()
        .expect("arrow transform");
    assert_close(
        arrow_transform.scale.x,
        0.5,
        EPS,
        "sync scales the arrowhead with the pull",
    );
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
    assert_close(px(node.width), 40.0, EPS, "refresh surface diameter");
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
            .map(|elevation| elevation.level),
        Some(ElevationLevel::Level2),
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
    assert_close(
        app.world()
            .entity(refresh)
            .get::<UiOpacity>()
            .expect("opacity")
            .0,
        0.5,
        EPS,
        "settle follows the pull",
    );
    // Travel follows position_factor (pull progress × 1.5): a half pull is
    // factor 0.75, i.e. 30 dp of the 40 dp displacement, so the surface sits
    // 10 dp above the edge. (The old settle-based mapping pinned -20 dp.)
    assert_close(
        px(app
            .world()
            .entity(refresh)
            .get::<UiTransform>()
            .expect("transform")
            .translation
            .y),
        -10.0,
        EPS,
        "the surface travels toward its displacement",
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
    assert_close(snapped.spin_radians, 0.0, EPS, "no spin during snap");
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
    assert_close(
        state.spin_radians,
        0.5 * REFRESH_SPIN_SPEED_RAD_PER_SEC,
        0.005,
        "spin angle after 0.5 s at the circular revolution speed",
    );
    assert_close(
        state.circular_rotation,
        0.5 / REFRESH_CIRCULAR_ROTATION_SECS,
        0.005,
        "2222 ms revolution phase after 0.5 s",
    );
    assert_close(
        state.circular_phase,
        0.5 / 1.333,
        0.005,
        "1333 ms sweep phase after 0.5 s",
    );
    let ring = app
        .world()
        .get::<Children>(refresh)
        .and_then(|children| children.iter().next().copied())
        .expect("refresh ring");
    let rotation = app
        .world()
        .entity(ring)
        .get::<UiTransform>()
        .expect("ring transform")
        .rotation
        .as_radians();
    assert!(rotation > 0.0, "the painted ring follows the spin");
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
    assert_close(state.spin_radians, 0.0, EPS, "spin frozen at rest");
    state.advance(1.0, true);
    assert_close(
        state.spin_radians,
        0.0,
        EPS,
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
