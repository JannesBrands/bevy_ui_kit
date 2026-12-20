//! WP-6 gesture-arena integration tests: nested surfaces resolve to one
//! winner per pointer, drag acceptance supersedes the tap family on the
//! same surface, an eager surface claims the arena at press and stops
//! the press from reaching ancestors, and a double-tap hold starves the
//! parent drag recognizer until the hold expires.
//!
//! Flutter references: `gestures/arena.dart:117-179` (per-pointer arena,
//! sweep at pointer-up gives the win to the first remaining member),
//! `:193-221` (hold postpones the sweep), `:226-292` (exactly one
//! member accepts, the rest are rejected); `gestures/eager.dart:19-30`
//! (`EagerGestureRecognizer` resolves accepted at press);
//! `gestures/multitap.dart:330` (first tap holds the arena for
//! `kDoubleTapTimeout`, 300 ms, `gestures/constants.dart:35`);
//! `gestures/constants.dart:65,76` (touch slop 18 dp, pan slop 36 dp).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use std::sync::Arc;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::events::{Pointer, PointerDrag, PointerDragStart, PointerRelease};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, Button};
use bevy_ui_foundation::input::{
    ArenaMode, GestureArenaKind, GestureArenaState, GestureDetector, GestureState,
};
use bevy_ui_foundation::prelude::*;

use super::common::{children_of, gesture_test_app};
use super::{bump, click_event, count, counter, pointer_at, press_at};

fn pointer_with_id(id: PointerId, x: f32, y: f32) -> Pointer {
    Pointer::new(
        id,
        Location {
            target: NormalizedRenderTarget::None {
                width: 800,
                height: 600,
            },
            position: Vec2::new(x, y),
        },
    )
}

fn release_id(app: &mut App, entity: Entity, id: PointerId, x: f32, y: f32) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer_with_id(id, x, y),
        button: PointerButton::Primary,
        hit: super::hit(),
    });
}

/// One full mouse tap in Bevy's delivery order (press, click, activation
/// via the surface's own click observer, release), mirroring
/// `pointer_tap` in `gestures_pending.rs`.
fn pointer_tap(app: &mut App, entity: Entity, x: f32, y: f32) {
    press_at(app, entity, x, y);
    app.world_mut().flush();
    app.world_mut()
        .trigger(click_event(entity, PointerButton::Primary, 1));
    app.update();
    app.update();
    release_id(app, entity, PointerId::Mouse, x, y);
    app.update();
}

fn updates(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

/// Nested tap detectors: the tap sweep at pointer-up resolves to the
/// deepest remaining tap member (`gestures/arena.dart:157-179`), so only
/// the inner detector fires even though the press, activation, and
/// release all bubble through the outer detector.
///
/// WP-22-2/F-02 distinguishes "outer recognizer armed, then rejected by
/// the arena" from the old "never armed": the inner surface used to
/// spawn a native `Button` whose press observer stopped propagation,
/// so the outer surface's press observer never ran. Asserting only
/// `outer == 0` after the tap cannot tell the two apart — the armed
/// state (pressed, primary pointer recorded, Tap arena member joined,
/// `Pressed` marker present) is pinned mid-gesture, before the sweep.
#[test]
fn nested_tap_detectors_only_inner_fires() {
    let mut app = gesture_test_app();
    let (inner_taps, outer_taps) = (counter(), counter());
    let outer = {
        let mut commands = app.world_mut().commands();
        let inner_fn = Arc::clone(&inner_taps);
        let inner = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&inner_fn));
        let outer_fn = Arc::clone(&outer_taps);
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&outer_fn))
            .child(inner)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let inner = children_of(&app, outer)[0];

    assert!(
        app.world().entity(inner).get::<Button>().is_none(),
        "inner surface spawns no native Button (WP-22-2/F-02)"
    );
    assert!(
        app.world().entity(outer).get::<Button>().is_none(),
        "outer surface spawns no native Button (WP-22-2/F-02)"
    );

    // Press only: both surfaces must be armed before any sweep runs.
    // A dummy window entity registers the `Window` component in this
    // headless world; without that registration the `PointerTraversal`
    // fetch inside Bevy's propagation loop fails and synthetic presses
    // never bubble (a real windowed app always has one). This mirrors
    // `mouse_region.rs::spawn_window`.
    let _window = app.world_mut().spawn(bevy::window::Window::default()).id();
    press_at(&mut app, inner, 10.0, 10.0);
    app.world_mut().flush();

    let outer_state = app.world().entity(outer).get::<GestureState>().unwrap();
    assert!(
        outer_state.pressed,
        "outer recognizer armed by the bubbled press"
    );
    assert_eq!(outer_state.primary_pointer, Some(PointerId::Mouse));
    assert_eq!(outer_state.press_position, Vec2::new(10.0, 10.0));
    assert!(
        app.world().entity(outer).get::<Pressed>().is_some(),
        "outer surface carries the Pressed marker while armed"
    );
    assert!(
        app.world().entity(inner).get::<Pressed>().is_some(),
        "inner surface carries the Pressed marker while armed"
    );
    let members: Vec<(Entity, GestureArenaKind)> = app
        .world()
        .resource::<GestureArenaState>()
        .members(PointerId::Mouse)
        .iter()
        .map(|member| (member.entity(), member.kind()))
        .collect();
    assert!(
        members.contains(&(outer, GestureArenaKind::Tap)),
        "outer tap recognizer joined the arena at press, got {members:?}"
    );
    assert!(members.contains(&(inner, GestureArenaKind::Tap)));

    // Complete the tap (click before release, Bevy's delivery order).
    app.world_mut()
        .trigger(click_event(inner, PointerButton::Primary, 1));
    updates(&mut app, 2);
    release_id(&mut app, inner, PointerId::Mouse, 10.0, 10.0);
    updates(&mut app, 1);

    assert_eq!(count(&inner_taps), 1, "innermost tap wins the sweep");
    assert_eq!(count(&outer_taps), 0, "outer tap rejected by the arena");
    let outer_state = app.world().entity(outer).get::<GestureState>().unwrap();
    assert_eq!(outer_state.taps, 0);
    assert!(
        !outer_state.pressed,
        "outer press state cleared at release, armed-then-rejected"
    );
    assert!(app.world().entity(outer).get::<Pressed>().is_none());
    assert!(app.world().entity(inner).get::<Pressed>().is_none());
    let inner_state = app.world().entity(inner).get::<GestureState>().unwrap();
    assert_eq!(inner_state.taps, 1);
}

/// Tap and drag on the same surface: once the drag crosses the 18 dp
/// touch hit slop (`gestures/constants.dart:65`) it accepts in the arena
/// and the tap family is rejected — the tap never fires on the
/// following release/activation (`gestures/arena.dart:235-240`).
#[test]
fn tap_and_drag_same_surface_only_drag_fires() {
    let mut app = gesture_test_app();
    let (taps, drag_starts, drag_ends) = (counter(), counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, start_fn, end_fn) = (
            Arc::clone(&taps),
            Arc::clone(&drag_starts),
            Arc::clone(&drag_ends),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&tap_fn))
            .on_drag_start(move |_, _| bump(&start_fn))
            .on_drag_end(move |_, _| bump(&end_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let touch = PointerId::Touch(1);
    app.world_mut()
        .trigger(bevy::picking::events::PointerPress {
            entity: detector,
            pointer: pointer_with_id(touch, 100.0, 100.0),
            button: PointerButton::Primary,
            hit: super::hit(),
            count: 1,
        });
    app.world_mut().trigger(PointerDragStart {
        entity: detector,
        pointer: pointer_with_id(touch, 100.0, 100.0),
        button: PointerButton::Primary,
        hit: super::hit(),
    });
    // 30 dp of travel: past the 18 dp hit slop, short of the pan slop.
    app.world_mut().trigger(PointerDrag {
        entity: detector,
        pointer: pointer_with_id(touch, 130.0, 100.0),
        button: PointerButton::Primary,
        distance: Vec2::new(30.0, 0.0),
        delta: Vec2::new(30.0, 0.0),
    });
    assert_eq!(count(&drag_starts), 1, "drag accepted past the hit slop");
    assert_eq!(
        app.world()
            .resource::<GestureArenaState>()
            .accepted_by(touch)
            .expect("arena accepter")
            .kind(),
        GestureArenaKind::Drag,
        "the drag member accepted the arena"
    );

    release_id(&mut app, detector, touch, 130.0, 100.0);
    app.world_mut().trigger(Activate { entity: detector });
    updates(&mut app, 2);

    assert_eq!(count(&drag_ends), 1, "accepted drag ends at release");
    assert_eq!(count(&taps), 0, "arena-rejected tap never fires");
}

/// An eager inner surface claims the arena at press
/// (`gestures/eager.dart:19-30`): its first recognizer resolves accepted
/// immediately and the press stops propagating, so the ancestor never
/// even arms its press state.
#[test]
fn eager_winner_claims_arena_at_press_and_blocks_ancestor() {
    let mut app = gesture_test_app();
    let (inner_taps, outer_taps) = (counter(), counter());
    let outer = {
        let mut commands = app.world_mut().commands();
        let inner_fn = Arc::clone(&inner_taps);
        let inner = GestureDetector::new()
            .opaque()
            .arena_mode(ArenaMode::EagerWinner)
            .on_tap(move |_| bump(&inner_fn));
        let outer_fn = Arc::clone(&outer_taps);
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&outer_fn))
            .child(inner)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let inner = children_of(&app, outer)[0];

    press_at(&mut app, inner, 10.0, 10.0);

    let inner_state = app.world().entity(inner).get::<GestureState>().unwrap();
    assert!(inner_state.pressed, "inner press armed");
    let outer_state = app.world().entity(outer).get::<GestureState>().unwrap();
    assert!(
        !outer_state.pressed,
        "eager claim stopped the press before it reached the ancestor"
    );
    let accepter = app
        .world()
        .resource::<GestureArenaState>()
        .accepted_by(PointerId::Mouse)
        .expect("eager accepter recorded at press");
    assert_eq!(accepter.entity(), inner);
    assert_eq!(accepter.kind(), GestureArenaKind::Tap);

    app.world_mut().flush();
    app.world_mut()
        .trigger(click_event(inner, PointerButton::Primary, 1));
    updates(&mut app, 2);
    release_id(&mut app, inner, PointerId::Mouse, 10.0, 10.0);
    updates(&mut app, 1);

    assert_eq!(count(&inner_taps), 1);
    assert_eq!(count(&outer_taps), 0);
}

/// Double-tap hold: after the first tap on the inner detector (which
/// registers `on_double_tap`), the arena is held for the 300 ms
/// `kDoubleTapTimeout` window (`gestures/multitap.dart:330`). A drag
/// sample during a second press inside that window is starved before
/// it reaches the parent drag recognizer; once the hold expires, the
/// parent drag recognizer accepts normally again.
#[test]
fn double_tap_hold_starves_parent_drag_until_hold_expires() {
    let mut app = gesture_test_app();
    let (inner_taps, inner_doubles, outer_drag_starts) = (counter(), counter(), counter());
    let outer = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, double_fn) = (Arc::clone(&inner_taps), Arc::clone(&inner_doubles));
        let inner = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&tap_fn))
            .on_double_tap(move |_| bump(&double_fn));
        let drag_fn = Arc::clone(&outer_drag_starts);
        let entity = GestureDetector::new()
            .opaque()
            .on_drag_start(move |_, _| bump(&drag_fn))
            .child(inner)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let inner = children_of(&app, outer)[0];

    // First tap: held inside the double-tap window, arena held.
    pointer_tap(&mut app, inner, 10.0, 10.0);
    assert_eq!(count(&inner_taps), 0, "first tap held for the window");
    assert!(
        app.world()
            .resource::<GestureArenaState>()
            .is_held(PointerId::Mouse),
        "double-tap member holds the arena"
    );

    // Second press inside the window, then a 40 dp drag sample: the
    // parent drag recognizer must not see it while the hold is pending.
    press_at(&mut app, inner, 10.0, 10.0);
    app.world_mut().trigger(PointerDrag {
        entity: inner,
        pointer: pointer_at(50.0, 10.0),
        button: PointerButton::Primary,
        distance: Vec2::new(40.0, 0.0),
        delta: Vec2::new(40.0, 0.0),
    });
    assert_eq!(
        count(&outer_drag_starts),
        0,
        "held arena starves the parent drag recognizer"
    );
    assert_eq!(count(&inner_doubles), 0);

    // Release the second press and let the 300 ms window expire.
    release_id(&mut app, inner, PointerId::Mouse, 50.0, 10.0);
    updates(&mut app, 4);
    assert!(
        !app.world()
            .resource::<GestureArenaState>()
            .is_held(PointerId::Mouse),
        "hold released at the double-tap timeout"
    );

    // The parent drag recognizer accepts a fresh drag again.
    app.world_mut()
        .trigger(bevy::picking::events::PointerPress {
            entity: outer,
            pointer: pointer_with_id(PointerId::Touch(3), 100.0, 100.0),
            button: PointerButton::Primary,
            hit: super::hit(),
            count: 1,
        });
    app.world_mut().trigger(PointerDragStart {
        entity: outer,
        pointer: pointer_with_id(PointerId::Touch(3), 100.0, 100.0),
        button: PointerButton::Primary,
        hit: super::hit(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: outer,
        pointer: pointer_with_id(PointerId::Touch(3), 140.0, 100.0),
        button: PointerButton::Primary,
        distance: Vec2::new(40.0, 0.0),
        delta: Vec2::new(40.0, 0.0),
    });
    assert_eq!(
        count(&outer_drag_starts),
        1,
        "parent drag accepts after the hold expired"
    );
}

/// Bug 4 regression (arena TTL in frames): a resolved arena whose
/// drag recognizer is still accepted and tracking must not be reaped
/// while the gesture is still in flight, even when no further
/// join/resolve/reject touches it. On the old code `idle_frames`
/// advanced every frame with no accepted-emission touch, so a closed
/// (winner-set) arena was reaped after `ARENA_RESOLVED_TTL_FRAMES`
/// (120) frames and the still-active drag silently lost its arena.
#[test]
fn accepted_drag_arena_survives_past_resolved_ttl_while_tracking() {
    let mut app = gesture_test_app();
    let (taps, drag_starts, drag_ends) = (counter(), counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, start_fn, end_fn) = (
            Arc::clone(&taps),
            Arc::clone(&drag_starts),
            Arc::clone(&drag_ends),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&tap_fn))
            .on_drag_start(move |_, _| bump(&start_fn))
            .on_drag_end(move |_, _| bump(&end_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let touch = PointerId::Touch(1);
    app.world_mut()
        .trigger(bevy::picking::events::PointerPress {
            entity: detector,
            pointer: pointer_with_id(touch, 100.0, 100.0),
            button: PointerButton::Primary,
            hit: super::hit(),
            count: 1,
        });
    app.world_mut().trigger(PointerDragStart {
        entity: detector,
        pointer: pointer_with_id(touch, 100.0, 100.0),
        button: PointerButton::Primary,
        hit: super::hit(),
    });
    app.world_mut().trigger(PointerDrag {
        entity: detector,
        pointer: pointer_with_id(touch, 130.0, 100.0),
        button: PointerButton::Primary,
        distance: Vec2::new(30.0, 0.0),
        delta: Vec2::new(30.0, 0.0),
    });
    assert_eq!(count(&drag_starts), 1, "drag accepted past the hit slop");
    // Close the arena (the post-down phase Flutter models with
    // `close`): the eager drag accept becomes the recorded winner.
    let winner = app
        .world_mut()
        .resource_mut::<GestureArenaState>()
        .close(touch)
        .expect("eager drag accept closes as winner");
    assert_eq!(winner.kind(), GestureArenaKind::Drag);

    // Stationary accepted drag: no further pointer samples at all for
    // well past the 120-frame resolved TTL.
    updates(&mut app, 130);

    let arena = app.world().resource::<GestureArenaState>();
    assert_eq!(
        arena.arena_count(),
        1,
        "arena of a still-tracking accepted drag must not be reaped"
    );
    assert_eq!(
        arena.accepted_by(touch).expect("drag accepter").kind(),
        GestureArenaKind::Drag,
        "accepted drag still owns its arena after the TTL window"
    );
    let _ = arena;

    release_id(&mut app, detector, touch, 130.0, 100.0);
    app.world_mut().trigger(Activate { entity: detector });
    updates(&mut app, 2);
    assert_eq!(count(&drag_ends), 1, "accepted drag ends at release");
    assert_eq!(count(&taps), 0, "arena-rejected tap never fires");
}

/// Press-observer order contract (`gesture_surface.rs` registration):
/// on one `PointerPress` the tap family joins first, then drag/pan,
/// then scale, so a surface with tap+drag+scale callbacks records its
/// arena members in exactly that order (same depth, join order kept).
/// This pins the registration sequence against accidental reordering.
#[test]
fn press_observers_join_arena_in_tap_drag_scale_order() {
    let mut app = gesture_test_app();
    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(|_| {})
            .on_drag_start(|_, _| {})
            .on_scale_start(|_, _| {})
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let touch = PointerId::Touch(9);
    app.world_mut()
        .trigger(bevy::picking::events::PointerPress {
            entity: detector,
            pointer: pointer_with_id(touch, 100.0, 100.0),
            button: PointerButton::Primary,
            hit: super::hit(),
            count: 1,
        });

    let kinds: Vec<GestureArenaKind> = app
        .world()
        .resource::<GestureArenaState>()
        .members(touch)
        .iter()
        .map(bevy_ui_foundation::GestureArenaMember::kind)
        .collect();
    assert_eq!(
        kinds,
        vec![
            GestureArenaKind::Tap,
            GestureArenaKind::Drag,
            GestureArenaKind::Scale,
        ],
        "press observers must join tap-family, then drag, then scale"
    );
}

/// WP-27-1/GEST-12: a secondary (right-button) press joins the
/// button-keyed `SecondaryTap` member on every surface in the hit
/// path, and the tap sweep at release/click resolves to the deepest
/// member (`gestures/arena.dart:157-179` sweep; Flutter's single
/// `TapGestureRecognizer` handling `kSecondaryButton` in
/// `gestures/tap.dart`) — only the inner detector fires.
#[test]
fn nested_secondary_taps_only_inner_fires() {
    let mut app = gesture_test_app();
    let (inner_taps, outer_taps, inner_ups, outer_ups) =
        (counter(), counter(), counter(), counter());
    let outer = {
        let mut commands = app.world_mut().commands();
        let inner_tap = Arc::clone(&inner_taps);
        let inner_up = Arc::clone(&inner_ups);
        let inner = GestureDetector::new()
            .opaque()
            .on_secondary_tap(move |_| bump(&inner_tap))
            .on_secondary_tap_up(move |_| bump(&inner_up));
        let outer_tap = Arc::clone(&outer_taps);
        let outer_up = Arc::clone(&outer_ups);
        let entity = GestureDetector::new()
            .opaque()
            .on_secondary_tap(move |_| bump(&outer_tap))
            .on_secondary_tap_up(move |_| bump(&outer_up))
            .child(inner)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let inner = children_of(&app, outer)[0];
    // Window registration so synthetic presses bubble (see
    // `nested_tap_detectors_only_inner_fires`).
    let _window = app.world_mut().spawn(bevy::window::Window::default()).id();

    press_button_id(&mut app, inner, PointerId::Mouse, PointerButton::Secondary);
    {
        let arena = app.world().resource::<GestureArenaState>();
        assert!(
            arena.is_member(PointerId::Mouse, inner, GestureArenaKind::SecondaryTap),
            "inner surface joined its button-keyed SecondaryTap member at press"
        );
        assert!(
            arena.is_member(PointerId::Mouse, outer, GestureArenaKind::SecondaryTap),
            "outer surface joined its button-keyed SecondaryTap member at press"
        );
    }
    app.world_mut()
        .trigger(click_event(inner, PointerButton::Secondary, 1));
    app.update();
    release_button_id(&mut app, inner, PointerId::Mouse, PointerButton::Secondary);
    app.update();

    assert_eq!(count(&inner_taps), 1, "inner secondary tap fires");
    assert_eq!(count(&inner_ups), 1, "inner secondary tap-up fires");
    assert_eq!(count(&outer_taps), 0, "outer secondary tap loses the sweep");
    assert_eq!(
        count(&outer_ups),
        0,
        "outer secondary tap-up loses the sweep"
    );
    let arena = app.world().resource::<GestureArenaState>();
    let winner = arena.winner(PointerId::Mouse).expect("arena resolved");
    assert_eq!(winner.entity(), inner);
    assert_eq!(winner.kind(), GestureArenaKind::SecondaryTap);
    let outer_state = app.world().entity(outer).get::<GestureState>().unwrap();
    assert_eq!(
        outer_state.secondary_taps, 0,
        "losing surface counts no tap"
    );
}

fn press_button_id(app: &mut App, entity: Entity, id: PointerId, button: PointerButton) {
    app.world_mut()
        .trigger(bevy::picking::events::PointerPress {
            entity,
            pointer: pointer_with_id(id, 10.0, 10.0),
            button,
            hit: super::hit(),
            count: 1,
        });
}

fn release_button_id(app: &mut App, entity: Entity, id: PointerId, button: PointerButton) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer_with_id(id, 10.0, 10.0),
        button,
        hit: super::hit(),
    });
}
