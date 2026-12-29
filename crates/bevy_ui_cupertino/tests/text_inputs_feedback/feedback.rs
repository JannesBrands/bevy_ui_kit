//! Feedback tests, split from `text_inputs_feedback`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use super::common::shared::hit_data;
use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::color::{Alpha, Color};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input_focus::InputFocus;
use bevy::math::Vec2;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::MinimalPlugins;
use bevy::ui::{BackgroundColor, Node, PositionType, ScrollPosition, UiTransform, Val};
use bevy::ui_widgets::ScrollbarDragState;
use bevy_ui_foundation::{
    IntoUiElement, ScrollContentWrapper, ScrollPanTracker, ScrollPhysics, ScrollView,
    ScrollbarThumbDrag, ScrollbarVisibility, UiFoundationPlugin,
};

use bevy_ui_cupertino::components::feedback::{
    ACTIVITY_INDICATOR_TICK_COLOR, CupertinoActivityIndicator, CupertinoActivityIndicatorState,
    CupertinoActivityTick, CupertinoFeedbackPlugin, CupertinoLinearActivityIndicator,
    CupertinoLinearActivityIndicatorBar, CupertinoLinearActivityIndicatorState,
    CupertinoLinearActivityIndicatorTrack, CupertinoRefreshControlState, CupertinoRefreshIndicator,
    CupertinoRefreshIndicatorMode, CupertinoScrollbar, CupertinoScrollbarThumb,
    CupertinoScrollbarTrack, CupertinoScrollbarVisibility, CupertinoSliverRefreshControl,
    REFRESH_ACTIVITY_INDICATOR_MARGIN_DP, REFRESH_ACTIVITY_INDICATOR_RADIUS_DP,
    REFRESH_INACTIVE_RESET_OVERSCROLL_FRACTION, REFRESH_INDICATOR_EXTENT_DP,
    REFRESH_TRIGGER_PULL_DISTANCE_DP, SCROLLBAR_DEFAULT_RADIUS_DP, SCROLLBAR_DRAGGED_RADIUS_DP,
    SCROLLBAR_DRAGGED_THICKNESS_DP, SCROLLBAR_MIN_OVERSCROLL_LENGTH_DP, SCROLLBAR_THICKNESS_DP,
    fast_out_slow_in,
};
use bevy_ui_cupertino::components::text_inputs::CupertinoTextInputsPlugin;
use bevy_ui_cupertino::foundation::{RAW_SCROLLBAR_MIN_THUMB_DP, ScrollViewState};
use bevy_ui_cupertino::foundations::CupertinoFoundationsPlugin;
use bevy_ui_cupertino::foundations::colors::{
    CupertinoBrightness, CupertinoColors, CupertinoUserInterfaceLevel,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

use super::common::{
    component_of, entities, node as node_of, single, spawn_widget, text_inputs_test_app, tick,
};
use super::{Captured, EPS, capture_events};

/// The painted alpha of a default-colour tick at `nominal_alpha`:
/// the tick colour re-solved against the theme scaffold backdrop.
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the sibling activity_solve test module in this test crate"
)]
pub(super) fn solved_default_tick_alpha(theme: &CupertinoThemeData, nominal_alpha: f32) -> f32 {
    let fg = theme.resolved_color(&ACTIVITY_INDICATOR_TICK_COLOR);
    bevy_ui_foundation::srgb_matched_alpha(
        fg,
        theme.resolved_scaffold_background_color(),
        nominal_alpha,
    )
}

/// Collects `(index, colour)` for every tick of one activity indicator.
fn tick_colors(app: &mut App, owner: Entity) -> Vec<(usize, Color)> {
    let mut query = app
        .world_mut()
        .query::<(&CupertinoActivityTick, &BackgroundColor)>();
    let world = app.world();
    let mut ticks: Vec<(usize, Color)> = query
        .iter(world)
        .filter(|(tick, _)| tick.owner == owner)
        .map(|(tick, background)| (tick.index, background.0))
        .collect();
    ticks.sort_by_key(|(index, _)| *index);
    ticks
}

// ---------------------------------------------------------------------------
// Feedback
// ---------------------------------------------------------------------------

#[test]
fn activity_indicator_rotates_one_revolution_per_second() {
    let mut app = text_inputs_test_app();
    let indicator = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoActivityIndicator::new().spawn(commands, parent, theme)
    });

    assert_eq!(
        entities::<CupertinoActivityTick>(&mut app).len(),
        8,
        "the spinner paints eight radial ticks"
    );
    let state = component_of::<CupertinoActivityIndicatorState>(&app, indicator);
    assert_eq!(state.radius, 10.0);
    assert_eq!(state.progress, 1.0);
    assert!(state.animating);
    assert_eq!(state.rotation, 0.0);

    tick(&mut app, Duration::from_millis(250));
    let rotation = component_of::<CupertinoActivityIndicatorState>(&app, indicator).rotation;
    assert!(
        (rotation - 0.25).abs() < EPS,
        "rotation after 250 ms: {rotation}"
    );

    tick(&mut app, Duration::from_millis(800));
    let rotation = component_of::<CupertinoActivityIndicatorState>(&app, indicator).rotation;
    assert!(
        (rotation - 0.05).abs() < EPS,
        "wrapped rotation: {rotation}"
    );
}

#[test]
fn determinate_progress_reveals_ticks() {
    assert_eq!(
        CupertinoActivityIndicatorState::partially_revealed(0.0).visible_tick_count(),
        0
    );
    assert_eq!(
        CupertinoActivityIndicatorState::partially_revealed(0.5).visible_tick_count(),
        4
    );
    assert_eq!(
        CupertinoActivityIndicatorState::partially_revealed(0.6).visible_tick_count(),
        5
    );
    assert_eq!(
        CupertinoActivityIndicatorState::new().visible_tick_count(),
        8
    );

    let mut app = text_inputs_test_app();
    let indicator = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoActivityIndicator::partially_revealed(0.5).spawn(commands, parent, theme)
    });
    app.update();

    let colors = tick_colors(&mut app, indicator);
    assert_eq!(colors.len(), 8);
    let visible: Vec<&(usize, Color)> = colors
        .iter()
        .filter(|(_, color)| color.alpha() > 0.0)
        .collect();
    assert_eq!(visible.len(), 4);
    // Visible ticks paint at the partial alpha re-solved against
    // the scaffold backdrop (see `solved_tick_color`).
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let expected_partial = solved_default_tick_alpha(&theme, 147.0 / 255.0);
    for (_, color) in visible {
        assert!((color.alpha() - expected_partial).abs() < EPS);
    }

    // The spinning pattern rotates with the state's rotation.
    let mut state = CupertinoActivityIndicatorState::new();
    assert!(state.tick_alpha(7) > state.tick_alpha(0));
    state.rotation = 0.25;
    assert_eq!(state.active_tick(), 2);

    // A dark appearance re-resolves the tick colour.
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .brightness = Some(CupertinoBrightness::Dark);
    app.update();
    let colors = tick_colors(&mut app, indicator);
    let expected = ACTIVITY_INDICATOR_TICK_COLOR.resolve(
        CupertinoBrightness::Dark,
        false,
        CupertinoUserInterfaceLevel::Base,
    );
    assert_eq!(colors[0].1.to_srgba().red, expected.to_srgba().red);
}

/// Ticks must spawn with their proper initial alpha (`tick_alpha(i)` at
/// rotation zero), not transparent: the spinner is visible on frame 0 even
/// without [`CupertinoFeedbackPlugin`] running its sync system.
#[test]
fn activity_indicator_spawns_with_initial_tick_alphas() {
    // No feedback plugin: only foundations (theme) are added, so no system
    // ever repaints the ticks after spawn.
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoFoundationsPlugin);

    let indicator = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoActivityIndicator::new().spawn(commands, parent, theme)
    });
    let state = component_of::<CupertinoActivityIndicatorState>(&app, indicator);
    assert_eq!(state.rotation, 0.0);
    let colors = tick_colors(&mut app, indicator);
    assert_eq!(colors.len(), 8);
    let spawn_theme = app.world().resource::<CupertinoThemeData>().clone();
    for (index, color) in &colors {
        let expected = solved_default_tick_alpha(&spawn_theme, state.tick_alpha(*index));
        assert!(
            state.tick_alpha(*index) > 0.0,
            "fully revealed tick {index} alpha"
        );
        assert!(
            (color.alpha() - expected).abs() < 0.002,
            "tick {index}: spawned alpha {} != solved tick_alpha {expected}",
            color.alpha()
        );
    }

    // Partially revealed: visible ticks spawn at the partial alpha, the rest
    // spawn transparent because `tick_alpha` itself is zero for them.
    let partial = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoActivityIndicator::partially_revealed(0.5).spawn(commands, parent, theme)
    });
    let partial_state = component_of::<CupertinoActivityIndicatorState>(&app, partial);
    for (index, color) in tick_colors(&mut app, partial) {
        let expected = solved_default_tick_alpha(&spawn_theme, partial_state.tick_alpha(index));
        assert!(
            (color.alpha() - expected).abs() < 0.002,
            "partial tick {index}: spawned alpha {} != solved tick_alpha {expected}",
            color.alpha()
        );
    }
}

#[test]
fn reduced_motion_freezes_the_spinner() {
    let mut app = text_inputs_test_app();
    app.world_mut()
        .resource_mut::<CupertinoThemeData>()
        .reduced_motion = true;
    let indicator = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoActivityIndicator::new().spawn(commands, parent, theme)
    });
    tick(&mut app, Duration::from_millis(500));
    assert_eq!(
        component_of::<CupertinoActivityIndicatorState>(&app, indicator).rotation,
        0.0
    );

    // A non-animating indicator also holds its frame even without Reduced Motion.
    let mut state = CupertinoActivityIndicatorState::new();
    state.animating = false;
    assert!(!state.advance(0.5, false));
    assert_eq!(state.rotation, 0.0);
}

#[test]
fn scrollbar_visibility_transitions() {
    let mut visibility = CupertinoScrollbarVisibility::new(
        bevy_ui_cupertino::foundation::ScrollAxis::Vertical,
        bevy_ui_cupertino::foundation::ScrollbarVisibilityMode::Auto,
    );
    assert_eq!(visibility.thickness, SCROLLBAR_THICKNESS_DP);
    assert_eq!(visibility.target_opacity(true), 0.0);
    assert_eq!(visibility.target_opacity(false), 0.0);

    // Hover fades the thumb in over 250 ms through fastOutSlowIn: halfway
    // through the linear controller the eased opacity is already ~0.776.
    visibility.advance(0.125, false, true, false, true, false);
    assert!((visibility.fade_progress - 0.5).abs() < EPS);
    assert!((visibility.opacity - fast_out_slow_in(0.5)).abs() < 1e-3);
    assert!((visibility.opacity - 0.7756).abs() < 1e-3);
    visibility.advance(0.125, false, true, false, true, false);
    assert!((visibility.opacity - 1.0).abs() < EPS);

    // Leaving hover starts the 1200 ms hold, then the fade-out.
    visibility.advance(1.0, false, false, false, true, false);
    assert!((visibility.idle_secs - 1.0).abs() < EPS);
    assert_eq!(visibility.target_opacity(true), 1.0);
    visibility.advance(0.25, false, false, false, true, false);
    assert_eq!(visibility.target_opacity(true), 0.0);
    assert!(visibility.opacity < 1.0);

    // Dragging grows the thumb from 3 dp to 8 dp over the full 100 ms:
    // halfway there it has covered half the 5 dp range.
    let mut dragging = CupertinoScrollbarVisibility::new(
        bevy_ui_cupertino::foundation::ScrollAxis::Vertical,
        bevy_ui_cupertino::foundation::ScrollbarVisibilityMode::Auto,
    );
    dragging.advance(0.05, false, false, true, true, false);
    assert!((dragging.thickness - 5.5).abs() < EPS);
    dragging.advance(0.05, false, false, true, true, false);
    assert!((dragging.thickness - SCROLLBAR_DRAGGED_THICKNESS_DP).abs() < EPS);

    // Reduced Motion snaps to the target frame.
    let mut snapped = CupertinoScrollbarVisibility::new(
        bevy_ui_cupertino::foundation::ScrollAxis::Vertical,
        bevy_ui_cupertino::foundation::ScrollbarVisibilityMode::Auto,
    );
    snapped.advance(0.0, false, false, true, true, true);
    assert_eq!(snapped.thickness, SCROLLBAR_DRAGGED_THICKNESS_DP);
    assert_eq!(snapped.opacity, 1.0);
}

#[test]
fn scrollbar_visibility_delegates_to_raw_primitive() {
    // WP-9/S-19 adoption: the delegated foundation value starts from
    // `new_raw` (18 dp min thumb, square corners), while the Cupertino
    // pinning keeps its own 3 dp thickness and iOS timings.
    let visibility = CupertinoScrollbarVisibility::new(
        bevy_ui_cupertino::foundation::ScrollAxis::Vertical,
        bevy_ui_cupertino::foundation::ScrollbarVisibilityMode::Auto,
    );
    let foundation = visibility.foundation;
    assert_eq!(
        foundation.min_thumb_length_px, RAW_SCROLLBAR_MIN_THUMB_DP,
        "raw primitive min thumb (18 dp), not the Material 48 dp"
    );
    assert_eq!(
        foundation.corner_radius_px, 0.0,
        "raw primitive square corners, not the Material stadium"
    );
    assert_eq!(
        foundation.base_thickness_px, SCROLLBAR_THICKNESS_DP,
        "Cupertino's own resting thickness pinning stays (3 dp)"
    );
    assert_eq!(foundation.hover_thickness_px, SCROLLBAR_THICKNESS_DP);
    assert_eq!(foundation.fade_duration_secs, 0.250);
    assert_eq!(foundation.time_to_fade_secs, 1.200);
}

#[test]
fn scrollbar_wraps_scroll_view_and_fades_on_scroll_and_drag() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, _theme| {
        CupertinoScrollbar::vertical()
            .extents(Vec2::new(0.0, 100.0), Vec2::new(0.0, 400.0))
            .spawn(commands, parent)
    });

    let track = single::<CupertinoScrollbarTrack>(&mut app);
    let thumb = single::<CupertinoScrollbarThumb>(&mut app);
    assert_eq!(
        component_of::<CupertinoScrollbarTrack>(&app, track).owner,
        root
    );
    assert_eq!(
        component_of::<CupertinoScrollbarThumb>(&app, thumb).track,
        track
    );
    // WP-23-9/CUP-05: no native `bevy_ui_widgets::Scrollbar` pair —
    // the track carries the foundation drag-geometry component (36 dp
    // minimum, 8 dp overscroll floor, 3 dp main-axis margin) and the
    // thumb carries the foundation drag bookkeeping, so drags ride
    // `apply_user_offset` (rubber-band + release fling) instead of
    // writing the clamped `ScrollPosition` directly.
    assert!(
        !app.world()
            .entity(track)
            .contains::<bevy::ui_widgets::Scrollbar>(),
        "the Cupertino track must not carry the native Scrollbar component"
    );
    let drag_visibility = component_of::<ScrollbarVisibility>(&app, track);
    assert_eq!(drag_visibility.min_thumb_length_px, 36.0);
    assert_eq!(drag_visibility.min_overscroll_length_px, Some(8.0));
    assert_eq!(drag_visibility.resolved_main_axis_margin_px(), 3.0);
    let _ = component_of::<ScrollbarThumbDrag>(&app, thumb);
    let _ = component_of::<ScrollPanTracker>(&app, thumb);
    assert_eq!(
        component_of::<ScrollViewState>(&app, root).content_extent.y,
        400.0
    );

    app.update();
    assert_eq!(
        component_of::<CupertinoScrollbarVisibility>(&app, track).opacity,
        0.0,
        "the iOS thumb is hidden at rest"
    );

    // Scrolling reveals it.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ScrollViewState>()
        .expect("scroll state")
        .offset
        .y = 50.0;
    tick(&mut app, Duration::from_millis(250));
    let visibility = component_of::<CupertinoScrollbarVisibility>(&app, track);
    assert!((visibility.opacity - 1.0).abs() < EPS);
    assert_eq!(node_of(&app, track).width, Val::Px(SCROLLBAR_THICKNESS_DP));

    // WP-23-9/CUP-05: the sync pass paints the thumb's percent
    // geometry from the foundation source — viewport 100 dp,
    // traversable 94 dp (100 − 2×3 dp margins), the 23.5 dp visible
    // extent floors at the 36 dp minimum, so the thumb is
    // 36/94 ≈ 38.3% tall.
    let thumb_node = node_of(&app, thumb);
    let expected_pct = 36.0 / 94.0 * 100.0;
    let Val::Percent(height_pct) = thumb_node.height else {
        panic!(
            "thumb height should be a percent, got {:?}",
            thumb_node.height
        );
    };
    assert!(
        (height_pct - expected_pct).abs() < EPS,
        "painted thumb height {height_pct}% vs {expected_pct}%"
    );

    // Dragging the thumb grows it to 8 dp.
    app.world_mut()
        .entity_mut(thumb)
        .get_mut::<ScrollbarDragState>()
        .expect("drag state")
        .dragging = true;
    tick(&mut app, Duration::from_millis(100));
    assert!(
        (component_of::<CupertinoScrollbarVisibility>(&app, track).thickness
            - SCROLLBAR_DRAGGED_THICKNESS_DP)
            .abs()
            < EPS
    );
    assert_eq!(
        node_of(&app, track).width,
        Val::Px(SCROLLBAR_DRAGGED_THICKNESS_DP)
    );

    // Releasing shrinks it back to the resting thickness.
    app.world_mut()
        .entity_mut(thumb)
        .get_mut::<ScrollbarDragState>()
        .expect("drag state")
        .dragging = false;
    tick(&mut app, Duration::from_millis(100));
    assert!(
        (component_of::<CupertinoScrollbarVisibility>(&app, track).thickness
            - SCROLLBAR_THICKNESS_DP)
            .abs()
            < EPS
    );
}

#[test]
fn refresh_threshold_triggers_exactly_once() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverRefreshControl::new().spawn(commands, parent, theme)
    });

    let mut state = component_of::<CupertinoRefreshControlState>(&app, root);
    assert!(state.pull(root, 40.0).is_none());
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Drag);
    assert!((state.progress() - 0.4).abs() < EPS);
    assert!(!state.mode.is_armed());

    let triggered = state.pull(root, 100.0).expect("armed at the threshold");
    assert!(state.mode.is_armed());
    assert!(
        state.pull(root, 140.0).is_none(),
        "the trigger latches for the gesture"
    );
    app.world_mut().trigger(triggered);
    assert_eq!(app.world().resource::<Captured>().refresh, vec![root]);

    state.release();
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Refresh);
    state.complete();
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Done);
    for _ in 0..8 {
        state.step(0.1, false);
    }
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Inactive);
    assert!(!state.armed);
    assert!(
        state.pull(root, 100.0).is_some(),
        "a later gesture triggers again"
    );
}

#[test]
fn refresh_control_drives_the_activity_indicator() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverRefreshControl::new().spawn(commands, parent, theme)
    });
    let indicator = single::<CupertinoRefreshIndicator>(&mut app);
    assert_eq!(
        component_of::<CupertinoRefreshIndicator>(&app, indicator).owner,
        root
    );

    // Dragging below the threshold reveals ticks determinately.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoRefreshControlState>()
        .expect("refresh state")
        .pull(root, 50.0);
    tick(&mut app, Duration::from_millis(100));
    let activity = component_of::<CupertinoActivityIndicatorState>(&app, indicator);
    assert!(!activity.animating);
    assert!((activity.progress - 0.5).abs() < EPS);
    assert_eq!(node_of(&app, root).height, Val::Px(50.0));

    // Crossing the threshold spins the indicator.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoRefreshControlState>()
        .expect("refresh state")
        .pull(root, 120.0);
    tick(&mut app, Duration::from_millis(100));
    let activity = component_of::<CupertinoActivityIndicatorState>(&app, indicator);
    assert!(activity.animating);
    assert_eq!(activity.progress, 1.0);
    assert_eq!(node_of(&app, root).height, Val::Px(60.0));

    // Releasing starts the refresh; completing it retracts the indicator.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoRefreshControlState>()
        .expect("refresh state")
        .release();
    tick(&mut app, Duration::from_millis(100));
    assert!(
        component_of::<CupertinoRefreshControlState>(&app, root)
            .mode
            .is_refreshing()
    );
    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoRefreshControlState>()
        .expect("refresh state")
        .complete();
    // The extent retracts on the physics spring: after 100 ms it is part
    // way home (not snapped, not linear), then settles inactive.
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(
        component_of::<CupertinoRefreshControlState>(&app, root).mode,
        CupertinoRefreshIndicatorMode::Done
    );
    let mid_height = match node_of(&app, root).height {
        Val::Px(height) => height,
        other => panic!("expected pixel height, got {other:?}"),
    };
    assert!(
        mid_height > 5.0 && mid_height < 55.0,
        "spring mid-retract height {mid_height}"
    );
    for _ in 0..8 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        component_of::<CupertinoRefreshControlState>(&app, root).mode,
        CupertinoRefreshIndicatorMode::Inactive
    );
    assert_eq!(node_of(&app, root).height, Val::Px(0.0));
}

#[test]
fn refresh_retract_springs_and_drag_opacity_uses_the_035_interval() {
    // Interval(0, 0.35, easeInOut) over determinate progress.
    let mut state = CupertinoRefreshControlState::new();
    let entity = Entity::PLACEHOLDER;
    let _ = state.pull(entity, 17.5);
    assert!((state.drag_indicator_opacity() - 0.5).abs() < 1e-3);
    let _ = state.pull(entity, 35.0);
    assert!((state.drag_indicator_opacity() - 1.0).abs() < EPS);

    // Spring retract: intermediate extent after finishing, settled by ~0.8 s.
    let mut springing = CupertinoRefreshControlState::new();
    let _ = springing.pull(entity, 100.0);
    springing.release();
    assert_eq!(springing.mode, CupertinoRefreshIndicatorMode::Refresh);
    springing.step(0.1, false);
    assert_eq!(springing.pulled_extent, springing.indicator_extent);
    springing.complete();
    assert_eq!(springing.mode, CupertinoRefreshIndicatorMode::Done);
    springing.step(0.1, false);
    let mid = springing.pulled_extent;
    assert!(mid > 5.0 && mid < 60.0, "mid-retract extent {mid}");
    assert_ne!(springing.mode, CupertinoRefreshIndicatorMode::Inactive);
    for _ in 0..8 {
        springing.step(0.1, false);
    }
    assert_eq!(springing.mode, CupertinoRefreshIndicatorMode::Inactive);
    assert_eq!(springing.pulled_extent, 0.0);
    assert!(!springing.armed);

    // Reduced Motion snaps the retract.
    let mut snapped = CupertinoRefreshControlState::new();
    let _ = snapped.pull(entity, 100.0);
    snapped.release();
    snapped.complete();
    snapped.step(0.0, true);
    assert_eq!(snapped.mode, CupertinoRefreshIndicatorMode::Inactive);
    assert_eq!(snapped.pulled_extent, 0.0);
}

#[test]
fn refresh_retract_progress_uses_trigger_distance_not_indicator_extent() {
    // Flutter's single `percentageComplete` is
    // pulledExtent / refreshTriggerPullDistance (100 dp by default),
    // clamped to 0..=1 (`cupertino/refresh.dart:378-382`) — the 60 dp
    // indicator extent never enters the done-radius scaling.
    let entity = Entity::PLACEHOLDER;
    let mut state = CupertinoRefreshControlState::new();
    assert_eq!(state.trigger_distance, REFRESH_TRIGGER_PULL_DISTANCE_DP);
    assert_eq!(state.indicator_extent, REFRESH_INDICATOR_EXTENT_DP);
    let _ = state.pull(entity, 30.0);
    assert!((state.retract_progress() - 0.3).abs() < EPS);
    let _ = state.pull(entity, 60.0);
    assert!(
        (state.retract_progress() - 0.6).abs() < EPS,
        "at the held extent, percentageComplete is 60/100, not 60/60"
    );

    // Swapped distances pin the denominator: 25 dp is half of a 50 dp
    // trigger, not an eighth of a 200 dp extent.
    let mut swapped = CupertinoRefreshControlState::new();
    swapped.trigger_distance = 50.0;
    swapped.indicator_extent = 200.0;
    let _ = swapped.pull(entity, 25.0);
    assert!((swapped.retract_progress() - 0.5).abs() < EPS);
}

#[test]
fn refresh_done_settles_at_ten_percent_of_trigger() {
    // `_inactiveResetOverscrollFraction = 0.1`
    // (`cupertino/refresh.dart:447-448`): `done` holds while extent >
    // trigger * 0.1 and resets to `inactive` at or below it
    // (`refresh.dart:551-553`) — 10 dp at the 100 dp default trigger,
    // regardless of the 60 dp indicator extent.
    assert!((REFRESH_INACTIVE_RESET_OVERSCROLL_FRACTION - 0.1).abs() < EPS);
    let entity = Entity::PLACEHOLDER;
    let mut state = CupertinoRefreshControlState::new();
    let _ = state.pull(entity, 100.0);
    state.release();
    state.step(0.1, false);
    assert_eq!(state.pulled_extent, REFRESH_INDICATOR_EXTENT_DP);
    state.complete();
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Done);

    // Just above the 10 dp reset threshold, a tiny step stays `done`.
    state.pulled_extent = 15.0;
    state.retract_velocity = 0.0;
    state.step(0.001, false);
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Done);
    assert!(state.pulled_extent > 10.0, "{}", state.pulled_extent);

    // At the threshold the next spring step crosses it and settles.
    state.pulled_extent =
        REFRESH_TRIGGER_PULL_DISTANCE_DP * REFRESH_INACTIVE_RESET_OVERSCROLL_FRACTION;
    state.retract_velocity = 0.0;
    state.step(0.016, false);
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Inactive);
    assert_eq!(state.pulled_extent, 0.0);
    assert!(!state.armed);
}

#[test]
fn refresh_aborted_drag_retracts_as_drag_not_done() {
    // Flutter's `drag` case: extent == 0 goes `inactive`, extent below
    // the trigger stays `drag` (`cupertino/refresh.dart:498-500`) —
    // a drag released short of the trigger never enters `done`.
    let entity = Entity::PLACEHOLDER;
    let mut state = CupertinoRefreshControlState::new();
    let _ = state.pull(entity, 50.0);
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Drag);

    // While still actively dragging, stepping must not spring the
    // extent home (the gesture owns it).
    state.step(0.1, false);
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Drag);
    assert_eq!(state.pulled_extent, 50.0);
    assert!(!state.drag_released);

    state.release();
    assert_eq!(
        state.mode,
        CupertinoRefreshIndicatorMode::Drag,
        "aborted drag stays drag, not done"
    );
    assert!(state.drag_released);
    assert_eq!(state.pulled_extent, 50.0, "release does not snap shut");

    // Retracting as drag: the extent springs down while the phase,
    // determinate progress and opacity follow it, then settles at 0.
    state.step(0.1, false);
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Drag);
    assert!(
        state.pulled_extent > 0.0 && state.pulled_extent < 50.0,
        "retracting extent {}",
        state.pulled_extent
    );
    assert!((state.progress() - state.pulled_extent / 100.0).abs() < EPS);
    for _ in 0..16 {
        state.step(0.1, false);
    }
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Inactive);
    assert_eq!(state.pulled_extent, 0.0);
    assert!(!state.drag_released);
    assert!(
        state.pull(entity, 100.0).is_some(),
        "a fresh gesture triggers again after the aborted drag"
    );
}

#[test]
fn refresh_aborted_drag_retracts_as_drag_in_step_system() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverRefreshControl::new().spawn(commands, parent, theme)
    });
    let indicator = single::<CupertinoRefreshIndicator>(&mut app);

    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoRefreshControlState>()
        .expect("refresh state")
        .pull(root, 50.0);
    tick(&mut app, Duration::from_millis(100));
    assert_eq!(node_of(&app, root).height, Val::Px(50.0));

    // Releasing below the trigger retracts through `drag`: the height
    // springs down and the indicator stays in its determinate
    // (non-animating) drag paint, never the done paint.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<CupertinoRefreshControlState>()
        .expect("refresh state")
        .release();
    tick(&mut app, Duration::from_millis(16));
    let state = component_of::<CupertinoRefreshControlState>(&app, root);
    assert_eq!(state.mode, CupertinoRefreshIndicatorMode::Drag);
    assert!(state.drag_released);
    assert!(
        state.pulled_extent > 0.0 && state.pulled_extent < 50.0,
        "retracting extent {}",
        state.pulled_extent
    );
    let activity = component_of::<CupertinoActivityIndicatorState>(&app, indicator);
    assert!(!activity.animating, "drag paint is partially revealed");
    assert!((activity.progress - state.progress()).abs() < EPS);

    for _ in 0..16 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        component_of::<CupertinoRefreshControlState>(&app, root).mode,
        CupertinoRefreshIndicatorMode::Inactive
    );
    assert_eq!(node_of(&app, root).height, Val::Px(0.0));
}

#[test]
fn scrollbar_custom_thickness_and_radius_animate_together() {
    let mut visibility = CupertinoScrollbarVisibility::new(
        bevy_ui_cupertino::foundation::ScrollAxis::Vertical,
        bevy_ui_cupertino::foundation::ScrollbarVisibilityMode::Auto,
    );
    visibility.resting_thickness = 4.0;
    visibility.dragged_thickness = 10.0;
    visibility.thickness = 4.0;
    visibility.resting_radius = 2.0;
    visibility.dragged_radius = 6.0;
    visibility.radius = 2.0;
    assert_eq!(
        visibility.min_overscroll_dp,
        SCROLLBAR_MIN_OVERSCROLL_LENGTH_DP
    );

    // Halfway through the 100 ms resize both values cover half range.
    visibility.advance(0.05, false, false, true, true, false);
    assert!(
        (visibility.thickness - 7.0).abs() < EPS,
        "{}",
        visibility.thickness
    );
    assert!(
        (visibility.radius - 4.0).abs() < EPS,
        "{}",
        visibility.radius
    );
    visibility.advance(0.05, false, false, true, true, false);
    assert_eq!(visibility.thickness, 10.0);
    assert_eq!(visibility.radius, 6.0);

    // Flutter defaults when nothing is overridden.
    let defaulted = CupertinoScrollbarVisibility::new(
        bevy_ui_cupertino::foundation::ScrollAxis::Vertical,
        bevy_ui_cupertino::foundation::ScrollbarVisibilityMode::Auto,
    );
    assert_eq!(defaulted.resting_radius, SCROLLBAR_DEFAULT_RADIUS_DP);
    assert_eq!(defaulted.dragged_radius, SCROLLBAR_DRAGGED_RADIUS_DP);
}

#[test]
fn linear_activity_indicator_paints_track_and_progress() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoLinearActivityIndicator::new(0.5).spawn(commands, parent, theme)
    });
    let bar = single::<CupertinoLinearActivityIndicatorBar>(&mut app);
    assert_eq!(
        app.world()
            .get::<CupertinoLinearActivityIndicatorBar>(bar)
            .unwrap()
            .owner,
        root
    );
    assert_eq!(node_of(&app, bar).width, Val::Percent(50.0));
    assert_eq!(node_of(&app, bar).height, Val::Px(4.5));
    let track = single::<CupertinoLinearActivityIndicatorTrack>(&mut app);
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    assert_eq!(
        app.world().get::<BackgroundColor>(track).unwrap().0,
        theme.resolved_color(&CupertinoColors::SYSTEM_FILL)
    );
    assert_eq!(
        app.world().get::<BackgroundColor>(bar).unwrap().0,
        theme.resolved_color(&CupertinoColors::ACTIVE_BLUE)
    );

    // Runtime progress changes repaint the bar width.
    app.world_mut()
        .get_mut::<CupertinoLinearActivityIndicatorState>(root)
        .unwrap()
        .progress = 0.25;
    app.update();
    assert_eq!(node_of(&app, bar).width, Val::Percent(25.0));
}

#[test]
fn activity_indicator_color_overrides_tick_colour() {
    let mut app = text_inputs_test_app();
    let owner = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoActivityIndicator::new()
            .color(CupertinoColors::SYSTEM_RED)
            .spawn(commands, parent, theme)
    });
    let (state_color, tick0_alpha) = {
        let state = app
            .world()
            .get::<CupertinoActivityIndicatorState>(owner)
            .unwrap();
        (state.color, state.tick_alpha(0))
    };
    assert_eq!(state_color, Some(CupertinoColors::SYSTEM_RED));
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let ticks = tick_colors(&mut app, owner);
    let (_, first) = ticks.iter().find(|(index, _)| *index == 0).expect("tick 0");
    let expected = theme
        .resolved_color(&CupertinoColors::SYSTEM_RED)
        .with_alpha(tick0_alpha);
    assert_eq!(*first, expected);
}

#[test]
fn refresh_margin_and_done_radius_shrink() {
    let mut app = text_inputs_test_app();
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverRefreshControl::new().spawn(commands, parent, theme)
    });
    let indicator_entity = indicator_entity(&mut app, root);
    let (indicator_owner, indicator_radius) = {
        let indicator = app
            .world()
            .get::<CupertinoRefreshIndicator>(indicator_entity)
            .unwrap();
        (indicator.owner, indicator.radius_dp)
    };
    assert_eq!(indicator_owner, root);
    // 16 dp margin between extent top and the indicator.
    assert_eq!(
        node_of(&app, indicator_entity).margin.top,
        Val::Px(REFRESH_ACTIVITY_INDICATOR_MARGIN_DP)
    );
    assert_eq!(indicator_radius, REFRESH_ACTIVITY_INDICATOR_RADIUS_DP);

    // Done at pulled extent 30: Flutter's `percentageComplete` is
    // pulled / trigger distance = 30 / 100 = 0.3
    // (`cupertino/refresh.dart:378-382`), *not* pulled / extent
    // (30 / 60 = 0.5), and the done case builds the default animating
    // indicator (animating=true, progress=1.0) shrunk to
    // `radius * percentageComplete` (`refresh.dart:432-434`).
    app.world_mut()
        .get_mut::<CupertinoRefreshControlState>(root)
        .unwrap()
        .mode = CupertinoRefreshIndicatorMode::Done;
    app.world_mut()
        .get_mut::<CupertinoRefreshControlState>(root)
        .unwrap()
        .pulled_extent = 30.0;
    app.update();
    let activity = app
        .world()
        .get::<CupertinoActivityIndicatorState>(indicator_entity)
        .unwrap();
    assert!(activity.animating, "done spinner keeps animating");
    assert_eq!(activity.progress, 1.0, "done spinner is fully revealed");
    assert!(
        REFRESH_ACTIVITY_INDICATOR_RADIUS_DP
            .mul_add(-0.3, activity.radius)
            .abs()
            < EPS,
        "done radius {} (expected radius * 30/100)",
        activity.radius
    );
}

/// Mouse pointer at the origin of a headless 800x600 target.
fn refresh_pointer() -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::ZERO,
        },
    )
}

/// Spawns a bouncing scroll view, a bound refresh overlay under it, and
/// one tall content node under the scroll content wrapper; returns
/// `(scroll, refresh, wrapper, content)`.
fn spawn_bound_refresh_scene(app: &mut App) -> (Entity, Entity, Entity, Entity) {
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let (scroll, refresh) = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let scroll = ScrollView::vertical()
            .physics(ScrollPhysics::Bouncing)
            .always_scrollable(true)
            .extents(Vec2::new(400.0, 400.0), Vec2::new(400.0, 1000.0))
            .spawn_into(&mut commands, Some(parent));
        let refresh = CupertinoSliverRefreshControl::new()
            .scroll_entity(scroll)
            .spawn(&mut commands, scroll, &theme);
        app.world_mut().flush();
        (scroll, refresh)
    };
    let wrapper = {
        let mut query = app
            .world_mut()
            .query::<(Entity, &ChildOf, &ScrollContentWrapper)>();
        let mut found = None;
        for (entity, child_of, _) in query.iter(app.world()) {
            if child_of.parent() == scroll {
                found = Some(entity);
            }
        }
        found.expect("scroll content wrapper")
    };
    let content = {
        let mut commands = app.world_mut().commands();
        let content = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(800.0),
                    ..Node::default()
                },
                ChildOf(wrapper),
            ))
            .id();
        app.world_mut().flush();
        content
    };
    (scroll, refresh, wrapper, content)
}

/// Press -> drag-start -> downward drags on the content, the sequence
/// the picking backend sends (a bare `PointerDrag` never scrolls).
fn drag_content_down(app: &mut App, content: Entity) {
    let pointer = refresh_pointer();
    app.world_mut().trigger(PointerPress {
        entity: content,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.world_mut().trigger(PointerDragStart {
        entity: content,
        pointer: pointer.clone(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    for distance_y in [60.0, 120.0, 180.0, 240.0, 300.0, 360.0] {
        app.world_mut().trigger(PointerDrag {
            entity: content,
            pointer: pointer.clone(),
            button: PointerButton::Primary,
            distance: Vec2::new(0.0, distance_y),
            delta: Vec2::new(0.0, 60.0),
        });
    }
}

#[test]
fn bound_refresh_is_driven_by_scroll_content_overscroll() {
    // Flutter reference: the sliver child is laid out into the overscroll
    // space the content drag creates above the content
    // (`cupertino/refresh.dart:132-167`), armed at the 100 dp trigger
    // distance and holding the 60 dp indicator extent while refreshing
    // (`refresh.dart:304-305` defaults, already pinned by the constants).
    let mut app = text_inputs_test_app();
    app.add_plugins(UiFoundationPlugin);
    capture_events(&mut app);
    let (scroll, refresh, wrapper, content) = spawn_bound_refresh_scene(&mut app);
    let state = component_of::<CupertinoRefreshControlState>(&app, refresh);
    assert_eq!(state.scroll_entity, Some(scroll));
    assert_eq!(
        CupertinoSliverRefreshControl::new().linked_scroll_entity(),
        None,
        "unbound by default (legacy fallback path)"
    );
    assert_eq!(
        CupertinoSliverRefreshControl::new()
            .bind_scroll(scroll)
            .linked_scroll_entity(),
        Some(scroll),
        "bind_scroll is the scroll_entity alias"
    );

    // The control is an absolute overlay at the viewport top: while
    // pulled it must not participate in layout (no push-down).
    let node = node_of(&app, refresh);
    assert_eq!(node.position_type, PositionType::Absolute);
    assert_eq!(node.top, Val::Px(0.0));
    assert_eq!(node.width, Val::Percent(100.0));

    // A drag on the refresh subtree itself must not feed a bound
    // control (only the scroll content's overscroll does).
    app.world_mut().trigger(PointerDrag {
        entity: refresh,
        pointer: refresh_pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 120.0),
        delta: Vec2::new(0.0, 120.0),
    });
    tick(&mut app, Duration::from_millis(16));
    assert_eq!(
        component_of::<CupertinoRefreshControlState>(&app, refresh).mode,
        CupertinoRefreshIndicatorMode::Inactive,
    );
    assert_eq!(app.world().resource::<Captured>().refresh, Vec::new());

    drag_content_down(&mut app, content);
    tick(&mut app, Duration::from_millis(16));

    // The rubber-banded overscroll crossed the 100 dp trigger exactly
    // once, arming the refresh; the overlay height holds the 60 dp
    // indicator extent while the pull extent itself keeps tracking.
    let state = component_of::<CupertinoRefreshControlState>(&app, refresh);
    assert_eq!(app.world().resource::<Captured>().refresh, vec![refresh]);
    assert!(
        state.mode.is_armed(),
        "mode after crossing: {:?}",
        state.mode
    );
    assert!(
        state.pulled_extent >= REFRESH_TRIGGER_PULL_DISTANCE_DP,
        "pulled extent {}",
        state.pulled_extent
    );
    assert_eq!(node_of(&app, refresh).height, Val::Px(60.0));

    // No push-down: the root ScrollPosition stays in its legal range and
    // the past-edge travel paints only through the content wrapper's
    // transform (foundation S-01), while the content node is untouched.
    assert_eq!(
        app.world().get::<ScrollPosition>(scroll).unwrap().0,
        Vec2::ZERO
    );
    assert_eq!(node_of(&app, content).height, Val::Px(800.0));
    let translation = app
        .world()
        .get::<UiTransform>(wrapper)
        .expect("wrapper carries the overscroll paint transform")
        .translation
        .y;
    let Val::Px(painted) = translation else {
        panic!("wrapper translation should be pixels, got {translation:?}");
    };
    assert!(
        (painted - state.pulled_extent).abs() < 1e-3,
        "wrapper paint {painted} vs pulled extent {}",
        state.pulled_extent
    );

    // Drag end releases the armed pull into the refresh hold before the
    // scroll springs back; completing the host refresh retracts to
    // inactive.
    app.world_mut().trigger(PointerDragEnd {
        entity: content,
        pointer: refresh_pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 360.0),
    });
    tick(&mut app, Duration::from_millis(16));
    assert!(
        component_of::<CupertinoRefreshControlState>(&app, refresh)
            .mode
            .is_refreshing(),
        "armed release enters the refresh hold"
    );
    app.world_mut()
        .entity_mut(refresh)
        .get_mut::<CupertinoRefreshControlState>()
        .expect("refresh state")
        .complete();
    for _ in 0..16 {
        tick(&mut app, Duration::from_millis(100));
    }
    assert_eq!(
        component_of::<CupertinoRefreshControlState>(&app, refresh).mode,
        CupertinoRefreshIndicatorMode::Inactive,
    );
    assert_eq!(
        app.world().resource::<Captured>().refresh,
        vec![refresh],
        "exactly one trigger for the whole gesture"
    );
}

#[test]
fn unbound_refresh_keeps_legacy_subtree_drag_fallback() {
    let mut app = text_inputs_test_app();
    capture_events(&mut app);
    let root = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSliverRefreshControl::new().spawn(commands, parent, theme)
    });
    assert_eq!(
        component_of::<CupertinoRefreshControlState>(&app, root).scroll_entity,
        None,
    );

    app.world_mut().trigger(PointerDrag {
        entity: root,
        pointer: refresh_pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 120.0),
        delta: Vec2::new(0.0, 120.0),
    });
    app.update();
    assert_eq!(app.world().resource::<Captured>().refresh, vec![root]);
    assert!(
        component_of::<CupertinoRefreshControlState>(&app, root)
            .mode
            .is_armed()
    );
    app.world_mut().trigger(PointerDragEnd {
        entity: root,
        pointer: refresh_pointer(),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 120.0),
    });
    assert!(
        component_of::<CupertinoRefreshControlState>(&app, root)
            .mode
            .is_refreshing()
    );
}

fn indicator_entity(app: &mut App, owner: Entity) -> Entity {
    let mut query = app
        .world_mut()
        .query::<(Entity, &CupertinoRefreshIndicator)>();
    query
        .iter(app.world())
        .find(|(_, indicator)| indicator.owner == owner)
        .map(|(entity, _)| entity)
        .expect("refresh indicator entity")
}

#[test]
fn plugins_are_idempotent() {
    let mut app = text_inputs_test_app();
    app.add_plugins(CupertinoTextInputsPlugin);
    app.add_plugins(CupertinoFeedbackPlugin);
    app.update();
    assert!(app.world().contains_resource::<InputFocus>());
    assert!(app.world().contains_resource::<CupertinoThemeData>());
}
