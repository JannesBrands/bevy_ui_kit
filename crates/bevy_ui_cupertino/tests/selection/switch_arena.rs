//! Switch tap-arena tests (CUP-01, WP-23-6), split out of
//! `switch.rs` to keep that file under the 1,000-line limit.
//!
//! Flutter model (`cupertino/switch.dart:757-762`): the tap and the
//! horizontal-drag recognizers compete in one gesture arena. The
//! drag accepts — and the tap loses — only once the primary travel
//! passes the kind-aware hit slop (`computeHitSlop`: touch
//! `kTouchSlop` 18 dp, mouse the precise 1 dp); a sub-slop press
//! releases as a tap. The Bevy port mirrors that with the
//! `dragged` arena token on `CupertinoSwitchState`, resolved
//! through the foundation's `compute_slops`/`GestureConfig`.

#![allow(clippy::module_name_repetitions)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::picking::events::{
    Pointer, PointerClick, PointerDrag, PointerDragEnd, PointerPress, PointerRelease,
};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::ui::Checked;
use bevy::ui_widgets::{Button, ButtonPlugin, Checkbox as UiCheckbox};

use bevy_ui_cupertino::CupertinoSelectionPlugin;
use bevy_ui_cupertino::components::selection::{
    CupertinoSwitch, CupertinoSwitchChanged, CupertinoSwitchState,
};
use bevy_ui_cupertino::foundation::{GestureConfig, K_TOUCH_SLOP};
use bevy_ui_cupertino::foundations::{
    CupertinoFoundationsPlugin, CupertinoHapticKind, CupertinoHapticRequested,
};

use super::common::{bevy_driven_app, selection_test_app, spawn_widget};
use super::{activate, collect, collected, key, pointer_at, press, release};

/// Builds a touch pointer at `x` on the logical 1280x720 surface
/// (the harness `pointer_at` is a mouse pointer, whose precise
/// 1 dp hit slop differs from the touch 18 dp gate).
fn touch_pointer_at(x: f32) -> Pointer {
    Pointer::new(
        PointerId::Touch(0),
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position: Vec2::new(x, 8.0),
        },
    )
}

/// Triggers a primary touch press at `x`.
fn press_touch(app: &mut App, entity: Entity, x: f32) {
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: touch_pointer_at(x),
        button: PointerButton::Primary,
        hit: super::hit_data(),
        count: 1,
    });
    app.update();
}

/// Triggers a primary touch release.
fn release_touch(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: touch_pointer_at(8.0),
        button: PointerButton::Primary,
        hit: super::hit_data(),
    });
    app.update();
}

/// Triggers one primary touch `PointerDrag` with an incremental
/// `delta` and the cumulative travel `distance` from the press
/// point — the semantics Bevy's picking backend dispatches
/// (`distance` is total drag travel, `delta` the step since the
/// last event).
fn drag_travel(app: &mut App, entity: Entity, delta_x: f32, distance_x: f32) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: touch_pointer_at(8.0 + distance_x),
        button: PointerButton::Primary,
        distance: Vec2::new(distance_x, 0.0),
        delta: Vec2::new(delta_x, 0.0),
    });
    app.update();
}

/// Mouse-pointer counterpart of [`drag_travel`].
fn drag_travel_mouse(app: &mut App, entity: Entity, delta_x: f32, distance_x: f32) {
    app.world_mut().trigger(PointerDrag {
        entity,
        pointer: pointer_at(8.0 + distance_x),
        button: PointerButton::Primary,
        distance: Vec2::new(distance_x, 0.0),
        delta: Vec2::new(delta_x, 0.0),
    });
    app.update();
}

/// Triggers a primary touch pointer drag end at the given travel.
fn drag_end(app: &mut App, entity: Entity, distance_x: f32) {
    app.world_mut().trigger(PointerDragEnd {
        entity,
        pointer: touch_pointer_at(8.0 + distance_x),
        button: PointerButton::Primary,
        distance: Vec2::new(distance_x, 0.0),
    });
    app.update();
}

/// Triggers a primary pointer cancel.
fn cancel(app: &mut App, entity: Entity) {
    app.world_mut()
        .trigger(bevy::picking::events::PointerCancel {
            entity,
            pointer: touch_pointer_at(8.0),
            hit: super::hit_data(),
        });
    app.update();
}

fn switch_state(app: &App, switch: Entity) -> CupertinoSwitchState {
    app.world()
        .entity(switch)
        .get::<CupertinoSwitchState>()
        .expect("switch state")
        .clone()
}

fn spawn_switch(app: &mut App) -> Entity {
    spawn_widget(app, |commands, parent, theme| {
        CupertinoSwitch::new(false).spawn(commands, parent, theme)
    })
}

#[test]
fn sub_slop_jitter_keeps_the_tap_alive() {
    // CUP-01: a few pixels of jitter never accept the drag
    // recognizer (Flutter arena, `switch.dart:757-759`), so the
    // release is a tap and the following `Activate` toggles.
    // Regression: every `PointerDrag` used to set `dragged`, and
    // the `Activate` was swallowed.
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press_touch(&mut app, switch, 8.0);
    drag_travel(&mut app, switch, 4.0, 4.0);
    drag_travel(&mut app, switch, -3.0, 1.0);
    {
        let state = switch_state(&app, switch);
        assert!(!state.dragged, "sub-slop travel never wins the arena");
        assert!(state.pressed);
    }
    release_touch(&mut app, switch);
    assert!(
        !switch_state(&app, switch).value,
        "release alone commits nothing"
    );
    activate(&mut app, switch);
    assert!(switch_state(&app, switch).value, "the tap toggles");
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
}

#[test]
fn arena_latches_at_slop_boundary_and_stays_latched() {
    // Flutter (`gestures/constants.dart:60-65`): travel `>` kTouchSlop
    // (18 dp) is a drag; `<=` is not. Once accepted the drag stays
    // accepted for this press even if the pointer returns.
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press_touch(&mut app, switch, 8.0);
    drag_travel(&mut app, switch, K_TOUCH_SLOP, K_TOUCH_SLOP);
    assert!(
        !switch_state(&app, switch).dragged,
        "exactly kTouchSlop is not yet a drag"
    );
    drag_travel(&mut app, switch, 1.0, K_TOUCH_SLOP + 1.0);
    assert!(
        switch_state(&app, switch).dragged,
        "past kTouchSlop the drag wins the arena"
    );
    // Back under the slop: the arena result does not revert.
    drag_travel(&mut app, switch, -(K_TOUCH_SLOP + 1.0), 0.0);
    assert!(switch_state(&app, switch).dragged);

    release_touch(&mut app, switch);
    // The release commits nothing (drag fraction back at ~0), but
    // the arena-winning drag still swallows the click's Activate:
    // Flutter fires no tap after a won drag (`switch.dart:634-649`
    // drag-end path only).
    activate(&mut app, switch);
    assert!(!switch_state(&app, switch).value);
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);
    // The swallow consumed the token: a fresh activation toggles.
    activate(&mut app, switch);
    assert!(switch_state(&app, switch).value);
}

#[test]
fn committed_drag_release_inside_swallows_one_activate() {
    // Inside release after an arena-winning drag: the drag commit
    // at release is the single toggle; the click's `Activate`
    // right after it is swallowed exactly once.
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press_touch(&mut app, switch, 8.0);
    drag_travel(&mut app, switch, 40.0, 40.0);
    release_touch(&mut app, switch);
    assert!(switch_state(&app, switch).value, "release commits the drag");
    activate(&mut app, switch);
    assert!(
        switch_state(&app, switch).value,
        "the following click Activate is swallowed, not a second toggle"
    );
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
    activate(&mut app, switch);
    assert!(
        !switch_state(&app, switch).value,
        "token consumed: the next activation toggles again"
    );
}

#[test]
fn outside_release_commit_leaves_no_stale_token() {
    // CUP-01 stale-token regression: a drag released outside the
    // switch commits via `PointerDragEnd` and no `Activate`
    // follows. The token must be cleared there, or the next
    // keyboard/semantics activation would be swallowed once.
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press_touch(&mut app, switch, 8.0);
    drag_travel(&mut app, switch, 40.0, 40.0);
    drag_end(&mut app, switch, 40.0);
    {
        let state = switch_state(&app, switch);
        assert!(state.value, "drag end commits the drag value");
        assert!(!state.dragged, "no token survives an outside release");
    }
    activate(&mut app, switch);
    assert!(
        !switch_state(&app, switch).value,
        "the next activation toggles instead of being swallowed"
    );
    assert_eq!(
        collected(&events),
        vec![
            CupertinoSwitchChanged {
                entity: switch,
                value: true,
            },
            CupertinoSwitchChanged {
                entity: switch,
                value: false,
            },
        ]
    );
}

#[test]
fn cancel_clears_the_arena_token() {
    // A cancelled press commits nothing and follows no `Activate`;
    // the token must not swallow a later activation.
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press_touch(&mut app, switch, 8.0);
    drag_travel(&mut app, switch, 40.0, 40.0);
    assert!(switch_state(&app, switch).dragged);
    cancel(&mut app, switch);
    {
        let state = switch_state(&app, switch);
        assert!(!state.value, "cancel commits nothing");
        assert!(!state.dragged, "cancel clears the token");
        assert!(!state.pressed);
    }
    activate(&mut app, switch);
    assert!(switch_state(&app, switch).value);
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
}

#[test]
fn mouse_drag_latches_at_the_precise_hit_slop() {
    // Flutter (`gestures/events.dart:2550-2563`, `computeHitSlop`):
    // mouse pointers are precise — the horizontal drag accepts
    // past `kPrecisePointerHitSlop` (1 dp), not the touch 18 dp, so
    // a 2 dp mouse move already wins the arena against the tap.
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press(&mut app, switch, 8.0);
    drag_travel_mouse(&mut app, switch, 0.5, 0.5);
    assert!(
        !switch_state(&app, switch).dragged,
        "0.5 dp is within the precise hit slop"
    );
    drag_travel_mouse(&mut app, switch, 1.5, 2.0);
    assert!(
        switch_state(&app, switch).dragged,
        "2 dp passes the precise hit slop"
    );

    release(&mut app, switch);
    activate(&mut app, switch);
    assert!(
        !switch_state(&app, switch).value,
        "the arena-winning drag swallows the click"
    );
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);
    activate(&mut app, switch);
    assert!(switch_state(&app, switch).value, "token consumed");
}

#[test]
fn gesture_config_touch_slop_drives_the_arena_gate() {
    // The gate resolves through the foundation's single slop
    // source: a host `GestureConfig` touch slop of 4 dp moves the
    // touch acceptance boundary from 18 dp to 4 dp.
    let mut app = selection_test_app();
    let mut config = GestureConfig::default();
    config.set_touch_slop_dp(4.0);
    app.world_mut().insert_resource(config);
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press_touch(&mut app, switch, 8.0);
    drag_travel(&mut app, switch, 3.0, 3.0);
    assert!(
        !switch_state(&app, switch).dragged,
        "3 dp <= custom 4 dp slop"
    );
    drag_travel(&mut app, switch, 2.0, 5.0);
    assert!(
        switch_state(&app, switch).dragged,
        "5 dp passes the custom slop"
    );

    release_touch(&mut app, switch);
    activate(&mut app, switch);
    assert!(!switch_state(&app, switch).value);
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);
}

#[test]
fn committed_drag_commits_when_activate_precedes_release() {
    // Bevy's picking backend dispatches a release inside the
    // switch as `PointerClick` -> `Activate` -> `PointerRelease`
    // -> `PointerDragEnd`: the swallowed `Activate` consumes the
    // arena token *before* the release finish runs. The drag
    // commit must still land at the finish, exactly once
    // (Flutter `_handleDragEnd`, `switch.dart:634-642`).
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press_touch(&mut app, switch, 8.0);
    drag_travel(&mut app, switch, 40.0, 40.0);
    {
        let state = switch_state(&app, switch);
        assert!(
            state.drag_value && !state.value,
            "drag proposes on, uncommitted"
        );
    }

    activate(&mut app, switch);
    {
        let state = switch_state(&app, switch);
        assert!(
            !state.value,
            "the click Activate is swallowed, no tap toggle"
        );
        assert!(!state.dragged, "the swallow consumed the token");
    }
    assert_eq!(collected(&events), [] as [CupertinoSwitchChanged; 0]);

    release_touch(&mut app, switch);
    assert!(
        switch_state(&app, switch).value,
        "the finish commits the drag value despite the consumed token"
    );
    drag_end(&mut app, switch, 40.0);
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }],
        "exactly one commit across activate/release/drag-end"
    );
}

#[test]
fn tap_activate_before_release_toggles_exactly_once() {
    // Backend order for a plain tap: `Activate` toggles first,
    // then the release finish runs. The finish must not commit
    // the stale press-start drag value back over the tap.
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press_touch(&mut app, switch, 8.0);
    activate(&mut app, switch);
    assert!(
        switch_state(&app, switch).value,
        "the tap toggles at Activate"
    );

    release_touch(&mut app, switch);
    drag_end(&mut app, switch, 0.0);
    assert!(
        switch_state(&app, switch).value,
        "the finish does not re-commit the press-start value"
    );
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
}

// ── Native `Checkbox` backend (F-15, WP-26-7) ─────────────────────────

/// Triggers one primary `PointerClick` on `entity`, as Bevy's picking
/// backend dispatches it after press/release.
fn click_only(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: pointer_at(8.0),
        button: PointerButton::Primary,
        hit: super::hit_data(),
        duration: std::time::Duration::from_millis(10),
        count: 1,
    });
    app.update();
}

/// Synthesizes the pointer sequence a real tap produces
/// (`Press` -> `Release` -> `Click`) on a switch.
fn click_native(app: &mut App, entity: Entity) {
    press(app, entity, 8.0);
    release(app, entity);
    click_only(app, entity);
}

#[test]
fn spawned_switch_carries_native_checkbox_without_button() {
    // F-15: the root is Bevy's `Checkbox` (plugin registered by
    // `CupertinoSelectionPlugin`), with `Checked` mirroring the
    // spawn value and no `Button` that could emit a duplicate
    // `Activate` beside the native `ValueChange` proposal.
    let mut app = selection_test_app();
    assert!(app.is_plugin_added::<bevy::ui_widgets::CheckboxPlugin>());
    let off = spawn_switch(&mut app);
    let world = app.world().entity(off);
    assert!(world.contains::<UiCheckbox>());
    assert!(!world.contains::<Button>());
    assert!(!world.contains::<Checked>());

    let on = spawn_widget(&mut app, |commands, parent, theme| {
        CupertinoSwitch::new(true).spawn(commands, parent, theme)
    });
    let world = app.world().entity(on);
    assert!(world.contains::<UiCheckbox>());
    assert!(!world.contains::<Button>());
    assert!(world.contains::<Checked>());
}

#[test]
fn native_click_toggles_once_and_mirrors_checked() {
    // `CheckboxPlugin` owns the click: one `ValueChange` proposal,
    // one Cupertino toggle, one `CupertinoSwitchChanged`, one Light
    // haptic (Flutter's tap path, `switch.dart:651-656,661`), and
    // the `Checked` mirror follows the committed value both ways.
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);
    let haptics = collect::<CupertinoHapticRequested>(&mut app, switch);

    click_native(&mut app, switch);
    assert!(switch_state(&app, switch).value, "the click toggles on");
    assert!(
        app.world().entity(switch).contains::<Checked>(),
        "`Checked` mirrors the committed value"
    );
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );
    assert_eq!(
        collected(&haptics),
        vec![CupertinoHapticRequested::new(
            switch,
            CupertinoHapticKind::Light
        )]
    );

    click_native(&mut app, switch);
    assert!(!switch_state(&app, switch).value);
    assert!(!app.world().entity(switch).contains::<Checked>());
    assert_eq!(
        collected(&events).last(),
        Some(&CupertinoSwitchChanged {
            entity: switch,
            value: false,
        })
    );
}

#[test]
fn native_space_and_enter_toggle_exactly_once() {
    // Bevy-driven shape (see `bevy_driven_app`): focused Space/Enter
    // reach `CheckboxPlugin`, whose `ValueChange` proposal is the
    // sole activation — exactly one toggle per key press.
    let (mut app, _window) = bevy_driven_app(|app| {
        app.add_plugins(ButtonPlugin);
        app.add_plugins(CupertinoFoundationsPlugin);
        app.add_plugins(CupertinoSelectionPlugin);
    });
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(switch, FocusCause::Navigated);

    key(&mut app, KeyCode::Space);
    assert!(switch_state(&app, switch).value, "Space toggles on");
    assert!(app.world().entity(switch).contains::<Checked>());
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );

    key(&mut app, KeyCode::Enter);
    assert!(!switch_state(&app, switch).value, "Enter toggles off");
    assert!(!app.world().entity(switch).contains::<Checked>());
    assert_eq!(
        collected(&events).last(),
        Some(&CupertinoSwitchChanged {
            entity: switch,
            value: false,
        })
    );
}

#[test]
fn native_click_after_arena_winning_drag_is_swallowed_once() {
    // The click after an arena-winning drag arrives as a native
    // `ValueChange` (not `Activate`): the `dragged` token swallows
    // it exactly once — the release finish already committed the
    // drag value — and the next semantic activation toggles again.
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    press_touch(&mut app, switch, 8.0);
    drag_travel(&mut app, switch, 40.0, 40.0);
    release_touch(&mut app, switch);
    assert!(switch_state(&app, switch).value, "release commits the drag");

    click_only(&mut app, switch);
    assert!(
        switch_state(&app, switch).value,
        "the native click after the won drag is swallowed, no toggle back"
    );
    assert!(!switch_state(&app, switch).dragged, "token consumed");
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }],
        "exactly one commit across drag + native click"
    );

    activate(&mut app, switch);
    assert!(
        !switch_state(&app, switch).value,
        "token consumed: the next activation toggles again"
    );
}

#[test]
fn host_checked_and_state_writes_reconcile_exactly_once() {
    // `ControlledSync` step reconcile (F-15): a host inserting
    // `Checked` directly leads natively (state adopts, one change
    // event); a host writing `state.value` directly leads own-side
    // (`Checked` mirrors, no event).
    let mut app = selection_test_app();
    let switch = spawn_switch(&mut app);
    let events = collect::<CupertinoSwitchChanged>(&mut app, switch);

    app.world_mut().entity_mut(switch).insert(Checked);
    app.update();
    assert!(
        switch_state(&app, switch).value,
        "the native `Checked` write adopts into the Cupertino state"
    );
    assert_eq!(
        collected(&events),
        vec![CupertinoSwitchChanged {
            entity: switch,
            value: true,
        }]
    );

    if let Some(mut state) = app.world_mut().get_mut::<CupertinoSwitchState>(switch) {
        state.value = false;
    }
    app.update();
    assert!(!switch_state(&app, switch).value);
    assert!(
        !app.world().entity(switch).contains::<Checked>(),
        "the own-side write mirrors into `Checked`"
    );
    assert_eq!(
        collected(&events).len(),
        1,
        "own-side programmatic writes emit no change event"
    );
}
