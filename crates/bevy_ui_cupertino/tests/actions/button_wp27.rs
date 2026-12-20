//! WP-27-1 button tests (CUP-21/22/50), split from `button` for the
//! 1,000-line limit.

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const,
    clippy::cast_precision_loss
)]

use std::time::Duration;

use bevy::app::App;
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};

use bevy_ui_cupertino::components::actions::{
    CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP, CUPERTINO_BUTTON_PRESSED_OPACITY, CupertinoButton,
    CupertinoButtonState,
};

use super::common::{actions_test_app, assert_close, button_state, root, theme, tick};

/// Spawns a button under `parent`.
fn spawn_button(app: &mut App, parent: Entity, button: CupertinoButton) -> Entity {
    let theme = theme(app);
    let mut commands = app.world_mut().commands();
    button.spawn(&mut commands, parent, &theme)
}

#[test]
fn pointer_press_starts_the_press_fade_eagerly() {
    // CUP-21: the fade starts on the raw `PointerPress`, without
    // waiting for the foundation's deferred `GestureTapDown` (arena
    // win / 100 ms press deadline). No `GestureTapDown` is ever
    // triggered here, and 60 ms of fade progress lands well inside
    // the 100 ms deadline window.
    let mut app = actions_test_app();
    let parent = root(&mut app);
    let button = spawn_button(&mut app, parent, CupertinoButton::new("Eager"));
    let other = spawn_button(&mut app, parent, CupertinoButton::new("Other"));
    app.update();

    let press_at = |button_kind: PointerButton| PointerPress {
        entity: button,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::new(10.0, 10.0),
            },
        ),
        button: button_kind,
        hit: HitData::new(button, 0.0, None, None),
        count: 1,
    };
    app.world_mut().trigger(press_at(PointerButton::Secondary));
    app.update();
    assert!(
        !button_state(&app, button).pressed,
        "a secondary press does not start the primary fade"
    );

    app.world_mut().trigger(press_at(PointerButton::Primary));
    app.update();
    let started = button_state(&app, button);
    assert!(started.pressed, "primary PointerPress starts the hold");
    assert_close(
        started.target_opacity(),
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "press fade target from PointerPress",
    );
    assert_close(started.opacity, 1.0, 1e-5, "the fade has not advanced yet");

    tick(&mut app, Duration::from_millis(60));
    let halfway = button_state(&app, button).opacity;
    assert!(
        halfway < 1.0 && halfway > CUPERTINO_BUTTON_PRESSED_OPACITY,
        "the fade advances from PointerPress alone: {halfway}"
    );
    assert!(
        !button_state(&app, other).pressed,
        "an unrelated button stays unpressed"
    );
}

#[test]
fn button_fade_queue_latest_target_wins() {
    // CUP-22 pure state machine: re-pressing before the running press
    // leg completes supersedes a queued release (the target equals
    // the running leg's, so the queue clears — Flutter's held-state
    // re-check) instead of bouncing back to full opacity.
    let mut state = CupertinoButtonState::default();
    state.press(CUPERTINO_BUTTON_PRESSED_OPACITY);
    assert!(state.advance(0.06, false), "press fade advances");
    let _ = state.release();
    assert_eq!(state.pending_target_opacity(), Some(1.0));

    state.press(CUPERTINO_BUTTON_PRESSED_OPACITY);
    assert_eq!(
        state.pending_target_opacity(),
        None,
        "re-press supersedes the queued release"
    );
    assert!(state.advance(0.06, false), "press fade completes");
    assert_close(
        state.opacity,
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "pressed opacity reached",
    );
    assert!(!state.is_fading(), "no leg remains in flight");
    let _ = state.advance(0.18, false);
    assert_close(
        state.opacity,
        CUPERTINO_BUTTON_PRESSED_OPACITY,
        1e-5,
        "the superseded release never runs",
    );
}

#[test]
fn button_press_slop_defaults_by_platform_with_builder_override() {
    // CUP-50/Flutter `tapMoveSlop()` (`button.dart:301-308`): 70 dp on
    // iOS/Android, 0 on desktop; the builder override wins anywhere.
    let expected_default = if cfg!(any(target_os = "ios", target_os = "android")) {
        70.0
    } else {
        0.0
    };
    assert_close(
        CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP,
        expected_default,
        1e-5,
        "platform slop default",
    );
    assert_close(
        CupertinoButton::new("Slop").press_slop,
        expected_default,
        1e-5,
        "builder default follows the platform",
    );
    assert_close(
        CupertinoButton::new("Slop").press_slop(0.0).press_slop,
        0.0,
        1e-5,
        "explicit zero override",
    );
    assert_close(
        CupertinoButton::new("Slop").press_slop(70.0).press_slop,
        70.0,
        1e-5,
        "explicit 70dp override",
    );
}
