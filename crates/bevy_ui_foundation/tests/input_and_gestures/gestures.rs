//! Gestures tests, split from `input_and_gestures`.
//!
//! Test bodies are unchanged from the original suite; only their
//! module placement and imports differ.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use bevy::app::App;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput, NativeKey};
use bevy::input_focus::FocusedInput;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerMove, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::ui::{BackgroundColor, InteractionDisabled, Pressed};
use bevy::ui_widgets::{Activate, Button};
use bevy::window::Window;
use bevy_ui_foundation::input::{
    GestureActivated, GestureLongPressed, GestureState, GestureTapCancelled, HitTestBehavior,
};
use bevy_ui_foundation::prelude::*;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;

use super::common::{gesture_test_app, test_app};
use super::{bump, click_event, count, counter, hit, pointer, pointer_at, press_at};

// ── Gesture callbacks (Flutter GestureDetector parity) ───────────────────────

#[test]
fn gesture_surfaces_map_flutter_hit_test_behavior() {
    let mut app = test_app();

    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    // Flutter's GestureDetector defaults to HitTestBehavior.deferToChild
    // *with* a child; a childless detector defaults to translucent so the
    // empty surface is not dead (`gesture_detector.dart` hit-test default).
    let pickable = app.world().entity(detector).get::<Pickable>().unwrap();
    assert!(pickable.is_hoverable && !pickable.should_block_lower);
    assert_eq!(
        *app.world()
            .entity(detector)
            .get::<HitTestBehavior>()
            .unwrap(),
        HitTestBehavior::Translucent
    );

    // An explicit deferToChild on a childless detector stays deferToChild.
    let explicit_defer = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .hit_test_behavior(HitTestBehavior::DeferToChild)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let pickable = app
        .world()
        .entity(explicit_defer)
        .get::<Pickable>()
        .unwrap();
    assert!(!pickable.is_hoverable && !pickable.should_block_lower);

    // InkWell defaults to HitTestBehavior.opaque, like Flutter's InkResponse.
    let ink_well = {
        let mut commands = app.world_mut().commands();
        let entity = InkWell::new().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let pickable = app.world().entity(ink_well).get::<Pickable>().unwrap();
    assert!(pickable.is_hoverable && pickable.should_block_lower);

    // Overrides map onto Pickable for both surfaces.
    let opaque = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .opaque()
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert!(
        app.world()
            .entity(opaque)
            .get::<Pickable>()
            .unwrap()
            .should_block_lower
    );

    let translucent = {
        let mut commands = app.world_mut().commands();
        let entity = InkWell::new().translucent().spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let pickable = app.world().entity(translucent).get::<Pickable>().unwrap();
    assert!(pickable.is_hoverable && !pickable.should_block_lower);
}

#[test]
fn gesture_callbacks_fire_tap_down_up_double_and_secondary() {
    let mut app = gesture_test_app();
    let taps = counter();
    let down = counter();
    let up = counter();
    let double = counter();
    let secondary = counter();

    let detector = {
        let mut commands = app.world_mut().commands();
        let mut detector = GestureDetector::new();
        {
            let counter = Arc::clone(&taps);
            detector = detector.on_tap(move |_| bump(&counter));
        }
        {
            let counter = Arc::clone(&down);
            detector = detector.on_tap_down(move |_| bump(&counter));
        }
        {
            let counter = Arc::clone(&up);
            detector = detector.on_tap_up(move |_| bump(&counter));
        }
        {
            let counter = Arc::clone(&double);
            detector = detector.on_double_tap(move |_| bump(&counter));
        }
        {
            let counter = Arc::clone(&secondary);
            detector = detector.on_secondary_tap(move |_| bump(&counter));
        }
        let entity = detector.spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    app.world_mut().trigger(PointerPress {
        entity: detector,
        pointer: pointer_at(12.0, 8.0),
        button: PointerButton::Primary,
        hit: hit(),
        count: 1,
    });
    // Flutter defers `onTapDown` until the arena win or the 100 ms press
    // deadline (`kPressTimeout`, `gestures/constants.dart:14`): nothing yet.
    assert_eq!(count(&down), 0);
    let state = *app.world().entity(detector).get::<GestureState>().unwrap();
    assert!(state.pressed);
    assert_eq!(state.press_position, Vec2::new(12.0, 8.0));

    app.world_mut().trigger(PointerRelease {
        entity: detector,
        pointer: pointer_at(12.0, 8.0),
        button: PointerButton::Primary,
        hit: hit(),
    });
    // The release is the arena win: the pending tap-down flushes first.
    assert_eq!(count(&down), 1, "tap-down flushed at the release win");
    assert_eq!(count(&up), 1);
    assert!(
        !app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .pressed
    );

    // Bevy's pointer backend classifies consecutive clicks; count 2 is a double tap.
    app.world_mut()
        .trigger(click_event(detector, PointerButton::Primary, 2));
    assert_eq!(count(&double), 1);
    assert_eq!(
        app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .double_taps,
        1
    );

    app.world_mut()
        .trigger(click_event(detector, PointerButton::Secondary, 1));
    assert_eq!(count(&secondary), 1);
    assert_eq!(
        app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .secondary_taps,
        1
    );

    // A real primary click activates through the surface's own click
    // observer exactly once. Bevy emits PointerClick before
    // PointerRelease, so mirror that order.
    app.world_mut().trigger(PointerPress {
        entity: detector,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
        count: 1,
    });
    // The surface press observer inserts the `Pressed` marker through a
    // deferred command; flush it so the following click observes the
    // pressed state, mirroring the real pointer backend where press and
    // click are dispatched in that order.
    app.world_mut().flush();
    app.world_mut()
        .trigger(click_event(detector, PointerButton::Primary, 1));
    // Two updates: queued observer commands are flushed at the next sync
    // point, and the activation is then *held* for the double-tap window
    // because this detector registers `on_double_tap` (300 ms,
    // `kDoubleTapTimeout`); it flushes as a single tap at the timeout.
    app.update();
    app.update();
    assert_eq!(count(&taps), 0, "tap held inside the double-tap window");
    app.update();
    app.update();
    app.update();
    assert_eq!(count(&taps), 1, "one activation per pointer click");
    assert_eq!(
        app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .taps,
        1
    );
    app.world_mut().trigger(PointerRelease {
        entity: detector,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit(),
    });
    assert_eq!(count(&up), 2);
}

const fn key_input(key_code: KeyCode, repeat: bool) -> KeyboardInput {
    KeyboardInput {
        key_code,
        logical_key: Key::Unidentified(NativeKey::Unidentified),
        state: ButtonState::Pressed,
        text: None,
        repeat,
        window: Entity::PLACEHOLDER,
    }
}

/// WP-22-2/F-02 keyboard path: with no native `Button` on the surface,
/// Enter/Space on the *focused* surface still emits `Activate`
/// (upstream `button_on_key_event` semantics), repeats and other keys
/// do not, and a focused descendant does not activate its ancestor
/// surface even though `FocusedInput` bubbles through it.
#[test]
fn surface_keyboard_activation_enter_space_repeat_and_focus_guard() {
    let mut app = gesture_test_app();
    let (inner_taps, outer_taps) = (counter(), counter());
    let outer = {
        let mut commands = app.world_mut().commands();
        let window = commands.spawn(Window::default()).id();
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
        (entity, window)
    };
    let (outer, window) = outer;
    let inner = first_child(&app, outer);
    assert!(
        app.world().entity(inner).get::<Button>().is_none(),
        "keyboard activation must not depend on a native Button"
    );

    let send_key = |app: &mut App, focused: Entity, input: KeyboardInput| {
        app.world_mut()
            .trigger(FocusedInput::new(focused, input, window));
        app.world_mut().flush();
        app.update();
    };

    send_key(&mut app, inner, key_input(KeyCode::Enter, false));
    assert_eq!(count(&inner_taps), 1, "focused Enter activates");
    assert_eq!(
        count(&outer_taps),
        0,
        "bubbled FocusedInput must not activate the ancestor surface"
    );

    send_key(&mut app, inner, key_input(KeyCode::Space, true));
    assert_eq!(count(&inner_taps), 1, "key repeat does not re-activate");

    send_key(&mut app, inner, key_input(KeyCode::Space, false));
    assert_eq!(count(&inner_taps), 2, "focused Space activates");

    send_key(&mut app, inner, key_input(KeyCode::Tab, false));
    assert_eq!(count(&inner_taps), 2, "Tab is not an activation key");
    assert_eq!(count(&outer_taps), 0);

    send_key(&mut app, outer, key_input(KeyCode::Enter, false));
    assert_eq!(count(&outer_taps), 1, "focused outer surface activates");
    assert_eq!(count(&inner_taps), 2);
}

/// WP-22-2/F-02 gating parity with upstream `Button`: an
/// `InteractionDisabled` surface gets neither the `Pressed` marker nor
/// a click `Activate` (so no tap), a secondary press never marks
/// `Pressed` (the primary tap recognizer owns that marker), and a
/// primary press/release cycle sets then clears it.
#[test]
fn surface_pressed_marker_disabled_secondary_and_release_gating() {
    let mut app = gesture_test_app();
    let taps = counter();
    let detector = {
        let mut commands = app.world_mut().commands();
        let tap_fn = Arc::clone(&taps);
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&tap_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let pressed = |app: &App| app.world().entity(detector).get::<Pressed>().is_some();

    // Disabled: no marker, no activation.
    app.world_mut()
        .entity_mut(detector)
        .insert(InteractionDisabled);
    press_at(&mut app, detector, 4.0, 4.0);
    app.world_mut().flush();
    assert!(!pressed(&app), "disabled surface must not insert Pressed");
    app.world_mut()
        .trigger(click_event(detector, PointerButton::Primary, 1));
    app.world_mut().flush();
    app.update();
    assert_eq!(count(&taps), 0, "disabled surface must not activate");
    app.world_mut().trigger(PointerRelease {
        entity: detector,
        pointer: pointer_at(4.0, 4.0),
        button: PointerButton::Primary,
        hit: hit(),
    });
    app.world_mut().flush();

    // Enabled again, secondary press: tracked as a secondary press by
    // the gesture state machine, but no primary `Pressed` marker.
    app.world_mut()
        .entity_mut(detector)
        .remove::<InteractionDisabled>();
    app.world_mut().trigger(PointerPress {
        entity: detector,
        pointer: pointer_at(4.0, 4.0),
        button: PointerButton::Secondary,
        hit: hit(),
        count: 1,
    });
    app.world_mut().flush();
    assert!(
        !pressed(&app),
        "secondary press must not insert the primary Pressed marker"
    );
    assert!(
        app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .secondary
            .pressed,
        "secondary sub-state still tracks the press"
    );

    // Primary press/release: marker set at press, cleared at release.
    app.world_mut().trigger(PointerRelease {
        entity: detector,
        pointer: pointer_at(4.0, 4.0),
        button: PointerButton::Secondary,
        hit: hit(),
    });
    press_at(&mut app, detector, 4.0, 4.0);
    app.world_mut().flush();
    assert!(pressed(&app), "primary press inserts Pressed");
    app.world_mut().trigger(PointerRelease {
        entity: detector,
        pointer: pointer_at(4.0, 4.0),
        button: PointerButton::Primary,
        hit: hit(),
    });
    app.world_mut().flush();
    assert!(!pressed(&app), "primary release removes Pressed");
}

/// One physical tap the way Bevy's pointer backend delivers it after
/// picking: press on the hit entity, flush the surface observer's
/// deferred `Pressed` marker, click, then release (existing gesture
/// tests above use the same order).
fn tap_via_pointer(app: &mut App, entity: Entity, x: f32, y: f32) {
    press_at(app, entity, x, y);
    app.world_mut().flush();
    app.world_mut()
        .trigger(click_event(entity, PointerButton::Primary, 1));
    app.update();
    app.update();
    release_at(app, entity, x, y);
    app.update();
}

fn first_child(app: &App, entity: Entity) -> Entity {
    app.world()
        .entity(entity)
        .get::<bevy::ecs::hierarchy::Children>()
        .and_then(|children| children.iter().next().copied())
        .expect("spawned child")
}

/// Flutter parity for the gallery anchor trigger ("Anchor menu"): the
/// pill is a 36 px-high coloured surface and the whole surface — not
/// only the centred label — is tappable (`main.dart` wraps a coloured
/// `Container` in the `GestureDetector`; Bevy merges that container
/// into the detector-typed root via `Styled`, so the root carries the
/// `BackgroundColor`). The picking backend filters a
/// `Pickable::IGNORE` root out of the hover map entirely, so a press
/// in the pill padding used to hit only the entities below the pill,
/// while a press on the text bubbled up from the text node and worked.
/// A painted root must therefore be hoverable over its full bounds,
/// while an unpainted `DeferToChild` root stays ignored.
#[test]
fn painted_gesture_detector_root_hits_over_full_pill_surface() {
    let mut app = gesture_test_app();
    let taps = counter();
    let down = counter();

    // The gallery anchor spawn shape (gallery.rs): a full-width 36 px
    // pill with `secondaryContainer` fill, centred 11 sp label.
    let detector = {
        let mut commands = app.world_mut().commands();
        let taps_fn = Arc::clone(&taps);
        let down_fn = Arc::clone(&down);
        let entity = GestureDetector::new()
            .on_tap(move |_| bump(&taps_fn))
            .on_tap_down(move |_| bump(&down_fn))
            .w_full()
            .h_px(36.0)
            .rounded(8.0)
            .bg(Color::srgb(0.85, 0.80, 0.90))
            .child(UiText::new("Anchor menu").size(11.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let entity = app.world().entity(detector);
    assert_eq!(
        entity.get::<BackgroundColor>().unwrap().0,
        Color::srgb(0.85, 0.80, 0.90),
        "the detector root itself carries the pill fill"
    );
    // Authored behavior stays Flutter's deferToChild default; only the
    // picking projection changes for the painted root.
    assert_eq!(
        *entity.get::<HitTestBehavior>().unwrap(),
        HitTestBehavior::DeferToChild
    );
    let pickable = entity.get::<Pickable>().unwrap();
    assert!(
        pickable.is_hoverable && !pickable.should_block_lower,
        "painted root is hoverable over its bounds but does not block lower entities"
    );

    // (8, 18): inside the 36 px-high pill near its left edge, far
    // outside the centred label's bounds. Picking delivers this press
    // to the detector root itself.
    tap_via_pointer(&mut app, detector, 8.0, 18.0);
    assert_eq!(count(&down), 1, "padding press reaches the detector");
    assert_eq!(count(&taps), 1, "padding press activates the detector");

    // The label centre still works, exactly once (the painted root does
    // not double-deliver presses that hit the text child).
    let text = first_child(&app, detector);
    tap_via_pointer(&mut app, text, 150.0, 18.0);
    assert_eq!(count(&down), 2, "text press reaches the detector once");
    assert_eq!(count(&taps), 2, "text press activates the detector once");

    // An unpainted detector keeps the deferToChild pin: sized and
    // padded, but with no painted surface of its own the empty area
    // still passes through to pickable children only.
    let bare = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .w_px(300.0)
            .h_px(36.0)
            .padding_xy(16.0, 0.0)
            .child(UiText::new("Anchor menu").size(11.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let pickable = app.world().entity(bare).get::<Pickable>().unwrap();
    assert!(
        !pickable.is_hoverable && !pickable.should_block_lower,
        "unpainted deferToChild root remains Pickable::IGNORE"
    );

    // The explicit pass-through opt-out wins over the painted upgrade.
    let ignored_painted = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .w_px(300.0)
            .h_px(36.0)
            .bg(Color::srgb(0.85, 0.80, 0.90))
            .pickable_ignore()
            .child(UiText::new("Anchor menu").size(11.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let pickable = app
        .world()
        .entity(ignored_painted)
        .get::<Pickable>()
        .unwrap();
    assert!(
        !pickable.is_hoverable && !pickable.should_block_lower,
        "pickable_ignore keeps a painted root transparent to picking"
    );
}

/// The other Flutter spelling of the same anchor trigger —
/// `GestureDetector(child: Container(colored, padded, child: Text))` —
/// keeps its shape after the painted-root change: the unpainted detector
/// root stays `Pickable::IGNORE` (deferToChild) and the coloured container
/// relies on the backend default (no `Pickable` component = hoverable +
/// blocking). End-to-end activation through the wrapped container is NOT
/// asserted here: the picking backend delivers presses per hovered entity
/// (the container), and manual trigger delivery in tests does not run the
/// same PointerTraversal propagation to the root — the gallery uses the
/// painted-root spelling covered by the test above.
#[test]
fn wrapped_coloured_container_root_stays_defer_to_child() {
    let mut app = gesture_test_app();

    let detector = {
        let mut commands = app.world_mut().commands();
        let entity = GestureDetector::new()
            .on_tap(|_| {})
            .child(
                Container::new()
                    .w_px(300.0)
                    .h_px(36.0)
                    .rounded(8.0)
                    .bg(Color::srgb(0.85, 0.80, 0.90))
                    .padding_xy(24.0, 10.0)
                    .child(UiText::new("Anchor menu").size(11.0)),
            )
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    let pickable = app.world().entity(detector).get::<Pickable>().unwrap();
    assert!(
        !pickable.is_hoverable && !pickable.should_block_lower,
        "unpainted detector root remains deferToChild"
    );

    let container = first_child(&app, detector);
    let container_entity = app.world().entity(container);
    assert!(
        container_entity.get::<BackgroundColor>().is_some(),
        "container carries the pill fill"
    );
    assert!(
        container_entity.get::<Pickable>().is_none(),
        "container relies on the backend default (hoverable, blocking)"
    );
}

#[test]
fn long_press_fires_after_timeout_and_cancels_on_slop() {
    let mut app = gesture_test_app();
    let long = counter();
    let event = counter();

    let detector = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&long);
        let entity = GestureDetector::new()
            .opaque()
            .on_long_press(move |_| bump(&counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    {
        let counter = Arc::clone(&event);
        app.world_mut()
            .entity_mut(detector)
            .observe(move |_: On<GestureLongPressed>| bump(&counter));
    }

    app.world_mut().trigger(PointerPress {
        entity: detector,
        pointer: pointer_at(0.0, 0.0),
        button: PointerButton::Primary,
        hit: hit(),
        count: 1,
    });
    // 100 ms per frame: 4 frames are below Flutter's 500 ms long-press timeout.
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(count(&long), 0);

    for _ in 0..8 {
        app.update();
    }
    assert_eq!(count(&long), 1, "long press fires once the timeout passes");
    assert_eq!(count(&event), 1);
    assert_eq!(
        app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .long_presses,
        1
    );

    // Still no repeat while the press is held.
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(count(&long), 1);

    // Moving past the long-press slop cancels the pending long press.
    let cancelled = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&long);
        let entity = GestureDetector::new()
            .opaque()
            .on_long_press(move |_| bump(&counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.world_mut().trigger(PointerPress {
        entity: cancelled,
        pointer: pointer_at(0.0, 0.0),
        button: PointerButton::Primary,
        hit: hit(),
        count: 1,
    });
    app.world_mut().trigger(PointerMove {
        entity: cancelled,
        pointer: pointer_at(40.0, 0.0),
        hit: hit(),
        delta: Vec2::new(40.0, 0.0),
    });
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(
        count(&long),
        1,
        "moving past the slop cancels the long press"
    );
}

/// Spawns a gesture detector counting the tap-cancel callback, the
/// `GestureTapCancelled` event, long-press, and tap-up separately.
fn spawn_gesture_probe(
    app: &mut App,
    cancel: &Arc<AtomicU32>,
    cancel_event: &Arc<AtomicU32>,
    long: &Arc<AtomicU32>,
    up: &Arc<AtomicU32>,
) -> Entity {
    let mut commands = app.world_mut().commands();
    let (cancel_fn, long_fn, up_fn) = (Arc::clone(cancel), Arc::clone(long), Arc::clone(up));
    let entity = GestureDetector::new()
        .opaque()
        .on_tap_cancel(move |_| bump(&cancel_fn))
        .on_long_press(move |_| bump(&long_fn))
        .on_tap_up(move |_| bump(&up_fn))
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    let cancel_event = Arc::clone(cancel_event);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |_: On<GestureTapCancelled>| bump(&cancel_event));
    entity
}

fn release_at(app: &mut App, entity: Entity, x: f32, y: f32) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer_at(x, y),
        button: PointerButton::Primary,
        hit: hit(),
    });
}

/// Flutter arena semantics (`gestures/constants.dart:29,65`,
/// `gestures/recognizer.dart:724-727`): a press that moves 24 dp — beyond
/// `kTouchSlop` = 18 dp — before the 500 ms long-press deadline rejects the
/// tap (`onTapCancel` / `GestureTapCancelled`, exactly once) and rejects
/// the long press, and the release afterwards reports no tap-up.
#[test]
fn press_then_move_24dp_cancels_tap_and_long_press() {
    let mut app = gesture_test_app();
    let (cancel, cancel_event, long, up) = (counter(), counter(), counter(), counter());
    let detector = spawn_gesture_probe(&mut app, &cancel, &cancel_event, &long, &up);

    press_at(&mut app, detector, 100.0, 100.0);
    // Flush the deferred tap-down past the 100 ms press deadline first:
    // Flutter only reports the cancel after a sent down.
    app.update();
    app.update();
    app.world_mut().trigger(PointerMove {
        entity: detector,
        pointer: pointer_at(100.0, 124.0),
        hit: hit(),
        delta: Vec2::new(0.0, 24.0),
    });
    app.update();
    assert_eq!(
        count(&cancel),
        1,
        "slop excess emits one tap-cancel callback"
    );
    assert_eq!(
        count(&cancel_event),
        1,
        "exactly one GestureTapCancelled event"
    );

    // Further travel past the slop must not re-emit the cancel.
    app.world_mut().trigger(PointerMove {
        entity: detector,
        pointer: pointer_at(100.0, 140.0),
        hit: hit(),
        delta: Vec2::new(0.0, 16.0),
    });
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(count(&cancel), 1, "tap-cancel is one-shot per press");
    assert_eq!(
        count(&cancel_event),
        1,
        "tap-cancel event is one-shot per press"
    );
    assert_eq!(count(&long), 0, "long press is rejected past the slop");

    release_at(&mut app, detector, 100.0, 140.0);
    app.update();
    assert_eq!(count(&up), 0, "a cancelled press emits no tap-up");
    let state = app.world().entity(detector).get::<GestureState>().unwrap();
    assert!(state.tap_cancelled);
    assert_eq!(state.long_presses, 0);
}

/// The gate path: Bevy dispatches `PointerDrag` to the press entity even
/// after the pointer leaves the surface bounds (where `PointerMove` stops
/// reaching the detector root), so drag travel past the slop must cancel
/// the tap and disarm the long press exactly like a move.
#[test]
fn press_then_drag_24dp_cancels_tap_and_long_press() {
    let mut app = gesture_test_app();
    let (cancel, cancel_event, long, up) = (counter(), counter(), counter(), counter());
    let detector = spawn_gesture_probe(&mut app, &cancel, &cancel_event, &long, &up);

    press_at(&mut app, detector, 100.0, 100.0);
    // Flush the deferred tap-down past the 100 ms press deadline first:
    // Flutter only reports the cancel after a sent down.
    app.update();
    app.update();
    app.world_mut().trigger(PointerDrag {
        entity: detector,
        pointer: pointer_at(100.0, 124.0),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 24.0),
        delta: Vec2::new(0.0, 24.0),
    });
    app.update();
    assert_eq!(count(&cancel), 1, "drag past the slop emits tap-cancel");
    assert_eq!(
        count(&cancel_event),
        1,
        "drag past the slop emits the event once"
    );

    for _ in 0..10 {
        app.update();
    }
    assert_eq!(count(&long), 0, "drag past the slop rejects long press");

    release_at(&mut app, detector, 100.0, 124.0);
    app.update();
    assert_eq!(count(&up), 0, "a drag-cancelled press emits no tap-up");
}

/// Travel within the slop (12 dp < `kTouchSlop` = 18 dp) keeps both
/// recognizers armed: the long press still fires at the 500 ms deadline
/// (Flutter's `didExceedDeadline`, `gestures/long_press.dart:642-647`) and
/// no tap-cancel is emitted.
#[test]
fn press_move_within_slop_then_hold_still_long_presses() {
    let mut app = gesture_test_app();
    let (cancel, cancel_event, long, up) = (counter(), counter(), counter(), counter());
    let detector = spawn_gesture_probe(&mut app, &cancel, &cancel_event, &long, &up);

    press_at(&mut app, detector, 0.0, 0.0);
    app.world_mut().trigger(PointerMove {
        entity: detector,
        pointer: pointer_at(12.0, 0.0),
        hit: hit(),
        delta: Vec2::new(12.0, 0.0),
    });
    for _ in 0..10 {
        app.update();
    }
    assert_eq!(count(&cancel), 0, "within-slop travel does not cancel");
    assert_eq!(
        count(&cancel_event),
        0,
        "no tap-cancel event within the slop"
    );
    assert_eq!(count(&long), 1, "within-slop hold still long-presses");

    release_at(&mut app, detector, 12.0, 0.0);
    app.update();
    // The long press won the arena, so the release reports the long-press
    // end instead of a tap-up (Flutter `gestures/long_press.dart:641-647`
    // rejects the tap recognizer on long-press accept).
    assert_eq!(count(&up), 0, "no tap-up after a fired long press");
}

/// B1+B10: a press that drags past the touch slop (the scroll arena win)
/// must not activate on release — no tap count, no `on_tap`, no
/// `GestureActivated`, no double/secondary tap — and its pressed state is
/// cleared the moment the slop breaks.
#[test]
fn drag_past_slop_suppresses_activate_click_and_clears_pressed() {
    let mut app = gesture_test_app();
    let (tap, activated, double, secondary, up) =
        (counter(), counter(), counter(), counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (tap_fn, double_fn, secondary_fn, up_fn) = (
            Arc::clone(&tap),
            Arc::clone(&double),
            Arc::clone(&secondary),
            Arc::clone(&up),
        );
        let entity = GestureDetector::new()
            .opaque()
            .on_tap(move |_| bump(&tap_fn))
            .on_double_tap(move |_| bump(&double_fn))
            .on_secondary_tap(move |_| bump(&secondary_fn))
            .on_tap_up(move |_| bump(&up_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    {
        let counter = Arc::clone(&activated);
        app.world_mut()
            .entity_mut(detector)
            .observe(move |_: On<GestureActivated>| bump(&counter));
    }

    press_at(&mut app, detector, 100.0, 100.0);
    assert!(
        app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .pressed
    );
    app.world_mut().trigger(PointerDrag {
        entity: detector,
        pointer: pointer_at(100.0, 140.0),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 40.0),
        delta: Vec2::new(0.0, 40.0),
    });
    app.update();
    let state = app.world().entity(detector).get::<GestureState>().unwrap();
    assert!(state.tap_cancelled, "slop excess cancels the tap");
    assert!(!state.pressed, "pressed clears when the tap cancels");

    release_at(&mut app, detector, 100.0, 140.0);
    // Bevy still derives a click (and the Button plugin an activation)
    // for the released press; both must be suppressed.
    app.world_mut()
        .trigger(click_event(detector, PointerButton::Primary, 2));
    app.world_mut()
        .trigger(click_event(detector, PointerButton::Secondary, 1));
    app.world_mut().trigger(Activate { entity: detector });
    app.update();

    assert_eq!(count(&tap), 0, "on_tap suppressed after drag past slop");
    assert_eq!(count(&activated), 0, "GestureActivated suppressed");
    assert_eq!(count(&double), 0, "double-tap suppressed");
    assert_eq!(count(&secondary), 0, "secondary-tap suppressed");
    assert_eq!(count(&up), 0, "tap-up suppressed for a cancelled press");
    let state = app.world().entity(detector).get::<GestureState>().unwrap();
    assert_eq!(state.taps, 0);
    assert_eq!(state.double_taps, 0);
    assert_eq!(state.secondary_taps, 0);

    // A fresh press resets the flags, so the next genuine tap activates.
    press_at(&mut app, detector, 100.0, 100.0);
    release_at(&mut app, detector, 100.0, 100.0);
    app.world_mut().trigger(Activate { entity: detector });
    // This detector registers `on_double_tap`, so the tap is held for the
    // 300 ms double-tap window and flushes as a single tap at the timeout.
    for _ in 0..4 {
        app.update();
    }
    assert_eq!(count(&tap), 1, "next genuine tap still activates");
    assert_eq!(count(&activated), 1);
}

/// Long-press-then-drag: once the long press fired, excess travel still
/// marks the press cancelled, so the release reports no tap-up and no
/// activation follows.
#[test]
fn long_press_then_drag_suppresses_tap_up_and_activate() {
    let mut app = gesture_test_app();
    let (long, up, tap) = (counter(), counter(), counter());
    let detector = {
        let mut commands = app.world_mut().commands();
        let (long_fn, up_fn, tap_fn) = (Arc::clone(&long), Arc::clone(&up), Arc::clone(&tap));
        let entity = GestureDetector::new()
            .opaque()
            .on_long_press(move |_| bump(&long_fn))
            .on_tap_up(move |_| bump(&up_fn))
            .on_tap(move |_| bump(&tap_fn))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };

    press_at(&mut app, detector, 0.0, 0.0);
    for _ in 0..8 {
        app.update();
    }
    assert_eq!(count(&long), 1, "stationary hold long-presses");

    app.world_mut().trigger(PointerDrag {
        entity: detector,
        pointer: pointer_at(0.0, 40.0),
        button: PointerButton::Primary,
        distance: Vec2::new(0.0, 40.0),
        delta: Vec2::new(0.0, 40.0),
    });
    app.update();
    let state = app.world().entity(detector).get::<GestureState>().unwrap();
    assert!(
        state.tap_cancelled,
        "travel past slop cancels the tap even after a long press fired"
    );
    assert!(!state.pressed);

    release_at(&mut app, detector, 0.0, 40.0);
    app.world_mut().trigger(Activate { entity: detector });
    app.update();
    assert_eq!(count(&up), 0, "no tap-up after long-press-then-drag");
    assert_eq!(count(&tap), 0, "no activation after long-press-then-drag");
    assert_eq!(
        app.world()
            .entity(detector)
            .get::<GestureState>()
            .unwrap()
            .taps,
        0
    );
}
