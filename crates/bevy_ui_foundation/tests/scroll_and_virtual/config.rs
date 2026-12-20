//! ScrollConfig tests (found-scroll-sliver WP-4, S-04/S-05/S-09/S-10).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::excessive_precision,
    clippy::suboptimal_flops,
    clippy::doc_markdown,
    clippy::field_reassign_with_default,
    clippy::items_after_statements,
    clippy::explicit_iter_loop,
    clippy::too_many_lines,
    clippy::redundant_clone,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::math::Vec2;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd, PointerDragStart};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy_ui_foundation::ScrollViewState;
use bevy_ui_foundation::input::GesturePointerKind;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::scroll::{
    ScrollBallisticOverride, ScrollBehaviorResource, ScrollConfig, ScrollDecelerationRate,
    ScrollDragDevice, ScrollDragDevices, ScrollPhysics, ScrollPhysicsPolicy, ScrollPlatform,
    ScrollSpringDescription,
};

use super::common::{scroll_test_app, tick};
use super::{drag_hit, send_wheel, tracker};

fn pointer_with_id(id: PointerId) -> Pointer {
    Pointer::new(
        id,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(100.0, 100.0),
        },
    )
}

fn trigger_drag_start_with(app: &mut App, entity: Entity, pointer: Pointer) {
    app.world_mut().trigger(PointerDragStart {
        entity,
        pointer,
        button: PointerButton::Primary,
        hit: drag_hit(),
    });
}

fn trigger_drag_with(app: &mut App, entity: Entity, pointer: Pointer, distance: Vec2, delta: Vec2) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
        delta,
    });
}

fn trigger_drag_end_with(app: &mut App, entity: Entity, pointer: Pointer, distance: Vec2) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer,
        button: PointerButton::Primary,
        distance,
    });
}

#[test]
fn platform_presets_match_flutter_scroll_behavior() {
    // iOS -> Bouncing Normal, macOS -> Bouncing Fast, everything else
    // Clamping (`widgets/scroll_configuration.dart:227-257`).
    let ios = ScrollConfig::platform(ScrollPlatform::Ios);
    assert_eq!(ios.physics, ScrollPhysics::Bouncing);
    assert_eq!(ios.deceleration_rate, ScrollDecelerationRate::Normal);
    // WP-1/SCROLL-02 precursor: the preset stamps the platform field
    // (the default config leaves it unset).
    assert_eq!(ios.platform, Some(ScrollPlatform::Ios));
    assert_eq!(ScrollConfig::default().platform, None);

    let macos = ScrollConfig::platform(ScrollPlatform::MacOs);
    assert_eq!(macos.physics, ScrollPhysics::Bouncing);
    assert_eq!(macos.deceleration_rate, ScrollDecelerationRate::Fast);

    for platform in [
        ScrollPlatform::Android,
        ScrollPlatform::Fuchsia,
        ScrollPlatform::Linux,
        ScrollPlatform::Windows,
    ] {
        let config = ScrollConfig::platform(platform);
        assert_eq!(config.physics, ScrollPhysics::Clamping, "{platform:?}");
        assert_eq!(
            config.deceleration_rate,
            ScrollDecelerationRate::Normal,
            "{platform:?}"
        );
    }

    // Builder defaults stay put: every device allowed, Shift flips,
    // nothing reversed/safe-area/shrink-wrapped, primary not
    // always-scrollable (no silent behaviour change).
    let default = ScrollConfig::default();
    assert_eq!(default.drag_devices, ScrollDragDevices::ALL);
    assert_eq!(
        default.pointer_axis_modifiers,
        vec![KeyCode::ShiftLeft, KeyCode::ShiftRight]
    );
    assert!(!default.reverse && !default.safe_area && !default.shrink_wrap);
    assert!(!default.always_scrollable);
    assert_eq!(default.physics, ScrollPhysics::Clamping);
}

#[test]
fn drag_devices_and_slop_resolution_follow_the_config() {
    let touch_only = ScrollConfig {
        drag_devices: ScrollDragDevices::TOUCH,
        ..ScrollConfig::default()
    };
    assert!(!touch_only.allows_pointer_kind(GesturePointerKind::Mouse));
    assert!(touch_only.allows_pointer_kind(GesturePointerKind::Touch));
    assert!(!touch_only.allows_pointer_kind(GesturePointerKind::Unknown));
    assert_eq!(
        ScrollConfig::device_for_kind(GesturePointerKind::Unknown),
        ScrollDragDevice::Pen
    );
    assert!(ScrollDragDevices::ALL.contains(ScrollDragDevice::TrackpadPan));
    assert!(
        !ScrollDragDevices::ALL
            .without(ScrollDragDevice::Mouse)
            .contains(ScrollDragDevice::Mouse)
    );

    // Overrides layer over the gesture resolution; invalid values are
    // ignored.
    let config = ScrollConfig {
        mouse_hit_slop_px: Some(4.0),
        touch_pan_slop_px: Some(f32::NAN),
        ..ScrollConfig::default()
    };
    assert_eq!(
        config.resolve_slops(GesturePointerKind::Mouse, 1.0, 2.0),
        (4.0, 2.0)
    );
    assert_eq!(
        config.resolve_slops(GesturePointerKind::Touch, 18.0, 36.0),
        (18.0, 36.0)
    );
}

#[test]
fn new_dimensions_preserve_overscroll_only_when_shrinking() {
    // S-05 RangeMaintaining: trailing overscroll distance survives a
    // shrinking extents change (50 px past the new 50 px edge).
    let mut state = ScrollViewState::default();
    state.physics = ScrollPhysics::Bouncing;
    state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 300.0));
    state.offset = Vec2::new(0.0, 150.0);
    state.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 250.0));
    assert_eq!(
        state.offset.y, 100.0,
        "50 px overscroll past the old edge rides the shrink to the new edge"
    );

    // With a running velocity the offset is not adjusted at all.
    let mut moving = ScrollViewState::default();
    moving.physics = ScrollPhysics::Bouncing;
    moving.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 300.0));
    moving.offset = Vec2::new(0.0, 150.0);
    moving.scroll_velocity = Vec2::new(0.0, 300.0);
    moving.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 250.0));
    assert_eq!(moving.offset.y, 150.0, "velocity != 0 must not teleport");

    // In-range offsets clamp into the shrunken range as before.
    let mut inside = ScrollViewState::default();
    inside.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 300.0));
    inside.offset = Vec2::new(0.0, 80.0);
    inside.set_extents(Vec2::new(0.0, 200.0), Vec2::new(0.0, 250.0));
    assert_eq!(inside.offset.y, 50.0);
}

#[test]
fn mouse_drag_rejected_when_drag_devices_exclude_mouse_but_touch_works() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .scroll_config(ScrollConfig {
                drag_devices: ScrollDragDevices::TOUCH,
                ..ScrollConfig::default()
            })
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert!(app.world().entity(root).contains::<ScrollConfig>());

    // Mouse drag start is filtered out.
    trigger_drag_start_with(&mut app, root, pointer_with_id(PointerId::Mouse));
    app.update();
    assert!(
        !tracker(&app, root).is_active(),
        "mouse drag must not drive a touch-only view"
    );

    // Touch drag start + travel scrolls (18 px touch slop applies).
    let touch = pointer_with_id(PointerId::Touch(7));
    trigger_drag_start_with(&mut app, root, touch.clone());
    trigger_drag_with(
        &mut app,
        root,
        touch,
        Vec2::new(0.0, -90.0),
        Vec2::new(0.0, -90.0),
    );
    app.update();
    let held = tracker(&app, root);
    assert!(
        held.is_active() && held.is_scrolling(),
        "touch drag drives the view"
    );
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(state.offset.y > 0.0, "touch drag moved the offset");
}

#[test]
fn reverse_config_flips_the_wheel_sign() {
    // F-03: a reversed view applies wheel deltas with flipped sign:
    // one notch that normally scrolls back 53 px scrolls forward.
    let spawn = |app: &mut App, reverse: bool| {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .offset(Vec2::new(0.0, 100.0))
            .scroll_config(ScrollConfig::default().with_reverse(reverse))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let mut app = scroll_test_app();
    let normal = spawn(&mut app, false);
    send_wheel(&mut app, 1.0);
    app.update();
    let state = app.world().entity(normal).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 47.0).abs() < 1e-3,
        "normal notch scrolls back to 47, got {}",
        state.offset.y
    );

    let mut app = scroll_test_app();
    let reversed = spawn(&mut app, true);
    send_wheel(&mut app, 1.0);
    app.update();
    let state = app
        .world()
        .entity(reversed)
        .get::<ScrollViewState>()
        .unwrap();
    assert!(
        (state.offset.y - 153.0).abs() < 1e-3,
        "reversed notch scrolls forward to 153, got {}",
        state.offset.y
    );
}

#[test]
fn shift_does_not_flip_phased_trackpad_pans() {
    // S-10: the modifier flip is mouse-only. With Shift held, a phased
    // trackpad pan (`Started`, pixel wheel) still applies its vertical
    // delta to a vertical view instead of swapping it to x.
    let mut app = scroll_test_app();
    let mut keys = ButtonInput::<KeyCode>::default();
    keys.press(KeyCode::ShiftLeft);
    app.insert_resource(keys);
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Pixel,
        x: 0.0,
        y: -10.0,
        window: Entity::PLACEHOLDER,
        phase: TouchPhase::Started,
    });
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert!(
        (state.offset.y - 53.0).abs() < 1e-3,
        "phased pan applies vertically despite Shift (10 * 5.3), got {}",
        state.offset.y
    );
}

#[test]
fn shrink_wrap_and_safe_area_reach_the_spawned_root() {
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .scroll_config(
                ScrollConfig::default()
                    .with_shrink_wrap(true)
                    .with_safe_area(true),
            )
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let node = app.world().entity(root).get::<bevy::ui::Node>().unwrap();
    assert_eq!(node.height, bevy::ui::Val::Auto, "shrink-wrapped height");
    assert!(
        app.world()
            .entity(root)
            .contains::<bevy_ui_foundation::SafeAreaNode>(),
        "safe_area config spawns SafeAreaNode on the root"
    );
}

#[test]
fn physics_policy_flattens_parent_chain_child_overrides_win() {
    // SCROLL-01/WP-1: Flutter composes physics as a parent chain
    // (`applyTo`/`buildParent`, `widgets/scroll_physics.dart:227-249`); the
    // policy resolution keeps child values and inherits only the child's
    // unset overrides from the parent.
    let parent = ScrollPhysicsPolicy::from_physics(ScrollPhysics::Bouncing)
        .with_min_fling_distance(24.0)
        .with_allow_implicit_scrolling(false)
        .with_recommend_deferred_loading(true)
        .with_spring_override(ScrollSpringDescription::FAST);
    // AlwaysScrollable(Bouncing) spelled as one policy: base Bouncing
    // plus the always-scrollable wrapper (Flutter
    // `AlwaysScrollableScrollPhysics(parent: BouncingScrollPhysics)`,
    // `widgets/scroll_physics.dart:1096-1097`).
    let child = ScrollPhysicsPolicy::from_physics(ScrollPhysics::Bouncing)
        .with_always_scrollable(true)
        .with_min_fling_distance(36.0)
        .with_parent(parent);
    let effective = child.resolve();
    assert_eq!(effective.physics, ScrollPhysics::Bouncing);
    assert!(
        effective.always_scrollable,
        "child always-scrollable wrapper applies"
    );
    assert_eq!(
        effective.min_fling_distance,
        Some(36.0),
        "child minFlingDistance beats the parent's 24"
    );
    assert_eq!(
        effective.drag_start_threshold,
        Some(3.5),
        "bouncing default threshold (widgets/scroll_physics.dart:929)"
    );
    assert!(
        !effective.allow_implicit_scrolling,
        "inherited from the parent"
    );
    assert!(effective.allow_selection_edge_scrolling);
    assert!(effective.recommend_deferred_loading);
    assert_eq!(
        effective.spring_override,
        Some(ScrollSpringDescription::FAST)
    );
    assert_eq!(
        effective.spring_description(ScrollDecelerationRate::Normal),
        ScrollSpringDescription::FAST,
        "the spring override outranks the base physics' spring"
    );

    // An invalid child override is skipped and the parent's value fills in.
    let invalid = ScrollPhysicsPolicy::from_physics(ScrollPhysics::Clamping)
        .with_min_fling_distance(f32::NAN)
        .with_parent(
            ScrollPhysicsPolicy::from_physics(ScrollPhysics::Clamping)
                .with_min_fling_distance(20.0),
        );
    assert_eq!(invalid.resolve().min_fling_distance, Some(20.0));

    // NeverScrollable defaults: implicit scrolling off, no threshold
    // (`widgets/scroll_physics.dart:1113`).
    let never = ScrollPhysicsPolicy::from_physics(ScrollPhysics::NeverScrollable).resolve();
    assert!(!never.allow_implicit_scrolling);
    assert_eq!(never.drag_start_threshold, None);
    assert_eq!(never.min_fling_distance, None);
}

#[test]
fn physics_policy_materializes_onto_spawned_state() {
    // WP-1: spawn flattens the policy onto `ScrollViewState` (no box chain
    // at runtime), including the AlwaysScrollable wrapper semantics.
    let mut app = scroll_test_app();
    let policy = ScrollPhysicsPolicy::from_physics(ScrollPhysics::Bouncing)
        .with_always_scrollable(true)
        .with_min_fling_distance(36.0)
        .with_recommend_deferred_loading(true)
        .with_allow_selection_edge_scrolling(false);
    let root = {
        let mut commands = app.world_mut().commands();
        // Fits-content extents: without always-scrollable the view would
        // reject user offsets entirely.
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 200.0))
            .physics_policy(policy)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Bouncing);
    assert!(state.always_scrollable, "policy always=true materialized");
    assert!(state.should_accept_user_offset());
    assert_eq!(state.min_fling_distance, Some(36.0));
    assert_eq!(state.drag_start_threshold, Some(3.5));
    assert!(state.allow_implicit_scrolling);
    assert!(!state.allow_selection_edge_scrolling);
    assert!(state.recommend_deferred_loading());
    let config = app.world().entity(root).get::<ScrollConfig>().unwrap();
    assert!(config.physics_policy.is_some());
    assert_eq!(config.physics, ScrollPhysics::Bouncing);
}

#[test]
fn builder_physics_outranks_policy_base_but_keeps_overrides() {
    // Resolve order: builder `.physics()` > policy base > config physics;
    // the policy's other overrides still apply, and the base-derived
    // defaults follow the physics that actually runs (clamping: no
    // drag-start threshold).
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .physics_policy(
                ScrollPhysicsPolicy::from_physics(ScrollPhysics::Bouncing)
                    .with_min_fling_distance(36.0),
            )
            .physics(ScrollPhysics::Clamping)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Clamping);
    assert_eq!(state.min_fling_distance, Some(36.0));
    assert_eq!(state.drag_start_threshold, None);
}

#[test]
fn scroll_config_change_rematerializes_policy_onto_state() {
    // WP-1: the sync pass re-flattens on every `ScrollConfig` change.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Clamping);
    assert_eq!(state.drag_start_threshold, None);

    // The inserted config carries the final base physics explicitly (the
    // spawn fold contract: `config.physics` is canonical after spawn).
    app.world_mut().entity_mut(root).insert(
        ScrollConfig::default()
            .with_physics(ScrollPhysics::Bouncing)
            .with_physics_policy(
                ScrollPhysicsPolicy::from_physics(ScrollPhysics::Bouncing)
                    .with_min_fling_distance(42.0),
            ),
    );
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Bouncing);
    assert_eq!(state.min_fling_distance, Some(42.0));
    assert_eq!(state.drag_start_threshold, Some(3.5));
}

#[test]
fn min_fling_distance_override_blocks_the_drag_fling_gate() {
    // SCROLL-01: a policy `minFlingDistance` override outranks the drag
    // gate's resolved hit slop (Flutter `minFlingDistance`,
    // `widgets/scroll_physics.dart:480`, consumed by `isFlingGesture`,
    // `gestures/monodrag.dart:944`). The same steady 1000 px/s drag flings
    // without the override and is gated to zero velocity with it.
    let run = |policy: Option<ScrollPhysicsPolicy>| {
        let mut app = scroll_test_app();
        let mut view =
            ScrollView::vertical().extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0));
        if let Some(policy) = policy {
            view = view.scroll_config(
                ScrollConfig::default()
                    .with_physics(ScrollPhysics::Clamping)
                    .with_physics_policy(policy),
            );
        }
        let root = {
            let mut commands = app.world_mut().commands();
            let entity = view.spawn_into(&mut commands, None);
            app.world_mut().flush();
            entity
        };
        let pointer = pointer_with_id(PointerId::Mouse);
        trigger_drag_start_with(&mut app, root, pointer.clone());
        for step in 1..=9 {
            tick(&mut app, 0.01);
            let distance = -10.0 * step as f32;
            trigger_drag_with(
                &mut app,
                root,
                pointer.clone(),
                Vec2::new(0.0, distance),
                Vec2::new(0.0, -10.0),
            );
            app.update();
        }
        trigger_drag_end_with(&mut app, root, pointer, Vec2::new(0.0, -90.0));
        app.update();
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .scroll_velocity
            .y
    };
    let control = run(None);
    assert!(
        control > 500.0,
        "control drag flings at ~1000 px/s, got {control}"
    );
    let gated = run(Some(
        ScrollPhysicsPolicy::from_physics(ScrollPhysics::Clamping).with_min_fling_distance(500.0),
    ));
    assert_eq!(
        gated, 0.0,
        "90 px of travel is within the 500 px policy minFlingDistance"
    );
}

#[test]
fn bouncing_drag_start_threshold_eases_first_delta_after_stillness() {
    // SCROLL-03 (Flutter `_adjustForScrollStartThreshold`,
    // `widgets/scroll_activity.dart:343-391`): after a >50 ms stillness the
    // next delta must break the 3.5 px threshold and eases in at
    // threshold / 3; following deltas pass whole again.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .scroll_config(ScrollConfig::platform(ScrollPlatform::Ios))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let offset_y = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y
    };
    let pointer = pointer_with_id(PointerId::Mouse);

    trigger_drag_start_with(&mut app, root, pointer.clone());
    // First move of the drag: the 9 px past the 1 px mouse slop break the
    // 3.5 px threshold and ease in at 3.5 / 3.
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        pointer.clone(),
        Vec2::new(0.0, -10.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    let eased = 3.5 / 3.0;
    assert!(
        (offset_y(&app) - eased).abs() < 1e-3,
        "first delta eases in at threshold/3, got {}",
        offset_y(&app)
    );

    // In motion: full deltas pass.
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        pointer.clone(),
        Vec2::new(0.0, -20.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    assert!((offset_y(&app) - (eased + 10.0)).abs() < 1e-3);

    // 60 ms stillness (zero-delta event re-arms the threshold), then the
    // next delta eases in at threshold / 3 again.
    tick(&mut app, 0.06);
    trigger_drag_with(
        &mut app,
        root,
        pointer.clone(),
        Vec2::new(0.0, -20.0),
        Vec2::ZERO,
    );
    app.update();
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        pointer.clone(),
        Vec2::new(0.0, -30.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    assert!(
        (offset_y(&app) - (eased * 2.0 + 10.0)).abs() < 1e-3,
        "post-stillness delta eases in again, got {}",
        offset_y(&app)
    );

    // And the following delta passes whole once more.
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        pointer,
        Vec2::new(0.0, -40.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    assert!((offset_y(&app) - (eased * 2.0 + 20.0)).abs() < 1e-3);
}

#[test]
fn clamping_drag_has_no_start_threshold() {
    // SCROLL-03 control: clamping physics configures no threshold
    // (`dragStartDistanceMotionThreshold` is bouncing-only), so the full
    // post-slop delta applies immediately — also after a stillness.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 5_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let offset_y = |app: &App| {
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y
    };
    let pointer = pointer_with_id(PointerId::Mouse);
    trigger_drag_start_with(&mut app, root, pointer.clone());
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        pointer.clone(),
        Vec2::new(0.0, -10.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    assert_eq!(offset_y(&app), 9.0, "full post-slop delta applies");

    tick(&mut app, 0.06);
    trigger_drag_with(
        &mut app,
        root,
        pointer.clone(),
        Vec2::new(0.0, -10.0),
        Vec2::ZERO,
    );
    app.update();
    tick(&mut app, 0.01);
    trigger_drag_with(
        &mut app,
        root,
        pointer,
        Vec2::new(0.0, -20.0),
        Vec2::new(0.0, -10.0),
    );
    app.update();
    assert_eq!(offset_y(&app), 19.0, "no easing after the stillness either");
}

#[test]
fn ballistic_override_component_replaces_the_past_edge_spring() {
    // FEHL-10/WP-1: a `createBallisticSimulation`-style factory rides its
    // own component (closures cannot live in the `PartialEq` config) and
    // replaces the spring the ballistic advance simulates past an edge.
    // State level first: a clamping view 50 px past its edge springs back
    // on the factory's very stiff spring instead of the physics default
    // spring; after 50 ms the stiff spring has landed on the edge while
    // the default is still travelling.
    let stiff = ScrollSpringDescription::new(1.0, 10_000.0, 200.0);
    let mut base = ScrollViewState::default();
    base.set_extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 300.0));
    let _ = base.jump_to(Vec2::new(0.0, 150.0));
    let ballistic = ScrollBallisticOverride::new(move |_| Some(stiff));
    let mut with_factory = base.clone();
    let _ = with_factory.advance_momentum_with_ballistic_override(0.05, false, Some(&ballistic));
    let mut without = base;
    let _ = without.advance_momentum(0.05, false);
    assert!(
        with_factory.offset.y < without.offset.y - 10.0,
        "stiff factory spring ({}) lands far ahead of the default ({})",
        with_factory.offset.y,
        without.offset.y
    );

    // ECS level: the sync pass feeds the root component into the same
    // advance (bouncing, mid-flight back toward the edge so the
    // stationary rubber-band spring does not take over).
    let run = |factory_spring: Option<ScrollSpringDescription>| {
        let mut app = scroll_test_app();
        let root = {
            let mut commands = app.world_mut().commands();
            let entity = ScrollView::vertical()
                .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 300.0))
                .physics(ScrollPhysics::Bouncing)
                .spawn_into(&mut commands, None);
            app.world_mut().flush();
            entity
        };
        if let Some(spring) = factory_spring {
            app.world_mut()
                .entity_mut(root)
                .insert(ScrollBallisticOverride::new(move |_| Some(spring)));
        }
        {
            let mut entity = app.world_mut().entity_mut(root);
            let mut state = entity.get_mut::<ScrollViewState>().unwrap();
            let _ = state.jump_to(Vec2::new(0.0, 150.0));
            state.scroll_velocity = Vec2::new(0.0, -500.0);
        }
        tick(&mut app, 0.1);
        app.world()
            .entity(root)
            .get::<ScrollViewState>()
            .unwrap()
            .offset
            .y
    };
    let ecs_with = run(Some(stiff));
    let ecs_without = run(None);
    assert!(
        ecs_with < 150.0 && ecs_without < 150.0,
        "both views travelled back toward the edge ({ecs_with} vs {ecs_without})"
    );
    assert!(
        (ecs_with - ecs_without).abs() > 2.0,
        "sync-fed factory spring ({ecs_with}) differs from the default ({ecs_without})"
    );
}

#[test]
fn scroll_behavior_resource_inherits_into_plain_scroll_view() {
    // SCROLL-02/WP-2: an app-wide resource (here the iOS preset,
    // `widgets/scroll_configuration.dart:227-257` — bouncing/normal)
    // applies to a `ScrollView::vertical()` that never set physics,
    // after the first sync pass.
    let mut app = scroll_test_app();
    app.insert_resource(
        ScrollBehaviorResource::platform(ScrollPlatform::Ios).with_config(
            ScrollConfig::platform(ScrollPlatform::Ios).with_drag_devices(ScrollDragDevices::TOUCH),
        ),
    );
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(
        state.physics,
        ScrollPhysics::Clamping,
        "spawn itself stays on the builder default"
    );
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Bouncing);
    assert_eq!(state.drag_start_threshold, Some(3.5));
    let config = app.world().entity(root).get::<ScrollConfig>().unwrap();
    assert_eq!(config.physics, ScrollPhysics::Bouncing);
    assert_eq!(config.platform, Some(ScrollPlatform::Ios));
    assert_eq!(config.drag_devices, ScrollDragDevices::TOUCH);

    // WP-24-8/SCROLL-04: inheritance is live (Flutter's
    // `updateShouldNotify` rebuilds, `scroll_configuration.dart:414-417`):
    // swapping the resource afterwards retro-changes the spawned view
    // through the `Changed<ScrollConfig>` sync path.
    app.insert_resource(ScrollBehaviorResource::platform(ScrollPlatform::Android));
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Clamping);
    let config = app.world().entity(root).get::<ScrollConfig>().unwrap();
    assert_eq!(config.platform, Some(ScrollPlatform::Android));
}

#[test]
fn explicit_builder_physics_beats_the_scroll_behavior_resource() {
    // Resolution order (WP-2): builder-explicit > resource. A view that
    // called `.physics(Clamping)` keeps clamping under an iOS resource,
    // while its unset sibling fields (drag devices) still inherit.
    let mut app = scroll_test_app();
    app.insert_resource(
        ScrollBehaviorResource::platform(ScrollPlatform::Ios).with_config(
            ScrollConfig::platform(ScrollPlatform::Ios).with_drag_devices(ScrollDragDevices::TOUCH),
        ),
    );
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .physics(ScrollPhysics::Clamping)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Clamping);
    assert_eq!(state.drag_start_threshold, None);
    let config = app.world().entity(root).get::<ScrollConfig>().unwrap();
    assert_eq!(config.drag_devices, ScrollDragDevices::TOUCH);
}

#[test]
fn passed_scroll_config_replaces_the_resource_wholesale() {
    // A `.scroll_config(...)` is the nearest config (the Flutter
    // `ScrollConfiguration` reading): the resource does not merge into
    // it — drag devices and physics stay exactly as passed.
    let mut app = scroll_test_app();
    app.insert_resource(
        ScrollBehaviorResource::platform(ScrollPlatform::Ios).with_config(
            ScrollConfig::platform(ScrollPlatform::Ios).with_drag_devices(ScrollDragDevices::TOUCH),
        ),
    );
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .scroll_config(ScrollConfig::default().with_drag_devices(ScrollDragDevices::MOUSE))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let config = app.world().entity(root).get::<ScrollConfig>().unwrap();
    assert_eq!(config.drag_devices, ScrollDragDevices::MOUSE);
    assert_eq!(config.physics, ScrollPhysics::Clamping);
    assert_eq!(config.platform, None);
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Clamping);
}

#[test]
fn scroll_behavior_resource_policy_materializes_onto_state() {
    // The resource's composable policy (SCROLL-01) inherits with its
    // base fold: bouncing + always-scrollable + minFlingDistance land
    // on the state through the sync pass's config-change materialization.
    let mut app = scroll_test_app();
    app.insert_resource(ScrollBehaviorResource::new(
        ScrollConfig::default().with_physics_policy(
            ScrollPhysicsPolicy::from_physics(ScrollPhysics::Bouncing)
                .with_always_scrollable(true)
                .with_min_fling_distance(42.0),
        ),
    ));
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 200.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Bouncing);
    assert!(
        state.always_scrollable,
        "policy always-scrollable inherited"
    );
    assert_eq!(state.min_fling_distance, Some(42.0));
}

#[test]
fn default_scroll_behavior_resource_changes_nothing() {
    // WP-2 step 1: with no host resource inserted (the plugin's
    // default), a plain view stays exactly on the historical defaults
    // — clamping physics, every drag device, no platform stamp.
    let mut app = scroll_test_app();
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let config = app.world().entity(root).get::<ScrollConfig>().unwrap();
    assert_eq!(*config, ScrollConfig::default());
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Clamping);
}

#[test]
fn scroll_behavior_resource_inherits_into_virtual_list() {
    // WP-2: virtual roots are builder spawns too — the same one-shot
    // inheritance lands on their `ScrollViewState`/`ScrollConfig`.
    let mut app = scroll_test_app();
    app.insert_resource(ScrollBehaviorResource::platform(ScrollPlatform::Ios));
    let root = {
        let mut commands = app.world_mut().commands();
        let entity = VirtualListView::new(100, 50.0, 200.0, |_index, commands, parent| {
            UiText::new("row").spawn_into(commands, Some(parent))
        })
        .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    let state = app.world().entity(root).get::<ScrollViewState>().unwrap();
    assert_eq!(state.physics, ScrollPhysics::Bouncing);
    let config = app.world().entity(root).get::<ScrollConfig>().unwrap();
    assert_eq!(config.physics, ScrollPhysics::Bouncing);
    assert_eq!(config.platform, Some(ScrollPlatform::Ios));
}

#[test]
fn scroll_behavior_scrollbars_switch_spawns_default_overlay() {
    // FEHL-06 theme part/WP-2: `scrollbars: Some(true)` gives a
    // builder-silent root the default-spec overlay; an explicit
    // `.show_scrollbar(true)` root keeps its (single) overlay either way.
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::query::With;

    let mut app = scroll_test_app();
    app.insert_resource(
        ScrollBehaviorResource::platform(ScrollPlatform::MacOs).with_scrollbars(true),
    );
    let plain = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let explicit = {
        let mut commands = app.world_mut().commands();
        let entity = ScrollView::vertical()
            .extents(Vec2::new(400.0, 200.0), Vec2::new(400.0, 1_000.0))
            .show_scrollbar(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();

    let track_count = |app: &mut App, root: Entity| {
        let mut tracks = app
            .world_mut()
            .query_filtered::<&ChildOf, With<bevy_ui_foundation::ScrollViewScrollbarTrack>>();
        tracks
            .iter(app.world())
            .filter(|child_of| child_of.parent() == root)
            .count()
    };
    assert_eq!(
        track_count(&mut app, plain),
        1,
        "resource switch spawns the default overlay on a silent root"
    );
    assert_eq!(
        track_count(&mut app, explicit),
        1,
        "explicit overlay stays single (no double spawn)"
    );
    let state = app.world().entity(plain).get::<ScrollViewState>().unwrap();
    assert!(state.show_scrollbar, "state mirrors the spawned overlay");
}
