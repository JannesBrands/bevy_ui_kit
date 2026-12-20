//! WP-23-3 dispatch-order tests (FOK-03/FOK-05/FOK-06), split from
//! `shortcuts.rs` for the 1,000-line limit.
//!
//! Covers the polling interleaved handler/shortcut walk (leaf
//! shortcuts beat ancestor handlers and vice versa), ancestor
//! `ActionOverrides` for descendant-established intents, and
//! logical-key / produced-character activators through polling
//! dispatch.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    deprecated,
    clippy::significant_drop_tightening,
    clippy::assert_is_empty
)]

use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::input::ButtonInput;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy_ui_foundation::input::{
    ActionInvoked, CharacterChord, FocusKeyFrameState, KeyChord, LogicalKeyChord, Shortcuts,
};
use bevy_ui_foundation::prelude::*;

use super::common::gesture_test_app;
use super::{bump, count, counter};

/// Presses every key in `keys` in the app's keyboard resource.
fn press_keys(app: &mut App, keys: &[KeyCode]) {
    let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    for key in keys {
        keyboard.press(*key);
    }
}

/// Releases every key in `keys` and clears their press edges.
fn release_keys(app: &mut App, keys: &[KeyCode]) {
    let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    for key in keys {
        keyboard.release(*key);
        keyboard.clear_just_pressed(*key);
    }
}

/// Presses `keys` for exactly one frame, then releases them.
fn tap_chord(app: &mut App, keys: &[KeyCode]) {
    press_keys(app, keys);
    app.update();
    release_keys(app, keys);
}

/// Points Bevy's `InputFocus` at `entity` (dispatch originates from
/// the focused entity's chain only).
fn focus_on(app: &mut App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Navigated);
}

/// Spawns `element` as a root and flushes the command queue.
fn spawn_root(app: &mut App, element: Shortcuts, parent: Option<Entity>) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = element.spawn_into(&mut commands, parent);
    app.world_mut().flush();
    entity
}

/// Writes one `KeyboardInput` message (message-only delivery shape).
fn write_key(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState) {
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key,
        state,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
}

// ── WP-23-3/FOK-03: interleaved handler/shortcut walk (polling) ────────────

#[test]
fn leaf_shortcut_consumption_beats_ancestor_handler_polling() {
    // Flutter's Shortcuts focus node sits in the leaf-to-root
    // onKeyEvent chain (`shortcuts.dart:1128-1141`): a leaf binding
    // that consumes the key wins before the ancestor handler runs.
    // (Pre-WP-23-3 every handler ran before shortcut resolution, so
    // the ancestor's Handled always won.)
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let ancestor_handler_calls = counter();
    let handler_counter = Arc::clone(&ancestor_handler_calls);
    let leaf_hits = counter();
    let leaf_counter = Arc::clone(&leaf_hits);

    let mut commands = app.world_mut().commands();
    let ancestor = commands.spawn_empty().id();
    commands
        .entity(ancestor)
        .insert(FocusKeyHandler::new(move |_, event| {
            if event.key_code == KeyCode::KeyS {
                bump(&handler_counter);
            }
            KeyEventResult::Handled
        }));
    let leaf = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&leaf_counter))
        .spawn_into(&mut commands, Some(ancestor));
    app.world_mut().flush();
    focus_on(&mut app, leaf);

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&leaf_hits), 1, "the leaf shortcut consumes first");
    assert_eq!(
        count(&ancestor_handler_calls),
        0,
        "the ancestor handler never runs once the leaf consumed the key"
    );
}

#[test]
fn ancestor_handler_handled_beats_root_shortcut_polling() {
    // The mirror image: an ancestor handler that handles stops the
    // chain before a root shortcut binding resolves.
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let handler_calls = counter();
    let handler_counter = Arc::clone(&handler_calls);
    let root_hits = counter();
    let root_counter = Arc::clone(&root_hits);

    let mut commands = app.world_mut().commands();
    let root = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&root_counter))
        .spawn_into(&mut commands, None);
    commands
        .entity(root)
        .insert(FocusKeyHandler::new(move |_, event| {
            if event.key_code == KeyCode::KeyS {
                bump(&handler_counter);
            }
            KeyEventResult::Handled
        }));
    let leaf = commands.spawn(ChildOf(root)).id();
    app.world_mut().flush();
    focus_on(&mut app, leaf);

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&handler_calls), 1, "the ancestor handler ran");
    assert_eq!(count(&root_hits), 0, "Handled suppresses the root shortcut");
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .stops(KeyCode::KeyS),
        "the handled record is visible to later passes this frame"
    );
}

// ── WP-23-3/FOK-06: ancestor overrides for descendant-established intents ──

#[test]
fn ancestor_override_answers_descendant_established_intent() {
    // Flutter's Actions walk consults each ancestor's dispatcher
    // (`actions.dart:1032-1045`): an ancestor override for an intent
    // a descendant binding established must win over the ancestor's
    // own Actions entry. (Pre-WP-23-3 the ancestor-Actions step ran
    // before the dispatcher was ever consulted off the binding
    // entity, so the override was unreachable here.)
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let events: Arc<Mutex<Vec<(Entity, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.add_observer(move |trigger: On<ActionInvoked>| {
        let event = trigger.event();
        sink.lock()
            .unwrap()
            .push((event.entity, event.intent.clone()));
    });

    let action_hits = counter();
    let override_hits = counter();
    let override_targets: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let action_counter = Arc::clone(&action_hits);
    let override_counter = Arc::clone(&override_hits);
    let target_sink = Arc::clone(&override_targets);

    let mut commands = app.world_mut().commands();
    let parent = Shortcuts::new()
        .action("save", move |_, _| bump(&action_counter))
        .override_action("save", move |entity, _| {
            target_sink.lock().unwrap().push(entity);
            bump(&override_counter);
        })
        .spawn_into(&mut commands, None);
    let child = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .spawn_into(&mut commands, Some(parent));
    app.world_mut().flush();
    focus_on(&mut app, child);

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&override_hits), 1, "the ancestor override ran");
    assert_eq!(
        count(&action_hits),
        0,
        "override-first beats ancestor Actions"
    );
    assert_eq!(
        *override_targets.lock().unwrap(),
        vec![child],
        "the override handler receives the binding (descendant) entity as target"
    );
    assert_eq!(
        *events.lock().unwrap(),
        vec![(parent, "save".to_owned())],
        "ActionInvoked targets the owning ancestor exactly once"
    );
}

// ── WP-23-3/FOK-05: logical/character activators through polling dispatch ──

#[test]
fn logical_chord_matches_layout_label_through_polling_dispatch() {
    // QWERTZ undo: physical KeyY cap produces logical "z". The
    // logical chord fires on that event; the physical KeyZ chord
    // does not (and vice versa for a US-position Z labelled "y").
    let mut app = gesture_test_app();
    app.add_message::<KeyboardInput>();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let undo_hits = counter();
    let physical_hits = counter();
    let undo_counter = Arc::clone(&undo_hits);
    let physical_counter = Arc::clone(&physical_hits);
    let surface = spawn_root(
        &mut app,
        Shortcuts::new()
            .bind_logical(
                LogicalKeyChord::new(Key::Character("z".into())).control(),
                "undo",
            )
            .bind(KeyChord::new(KeyCode::KeyZ).control(), "physical-z")
            .action("undo", move |_, _| bump(&undo_counter))
            .action("physical-z", move |_, _| bump(&physical_counter)),
        None,
    );
    focus_on(&mut app, surface);
    app.update();

    write_key(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Pressed,
    );
    app.update();
    write_key(
        &mut app,
        KeyCode::KeyY,
        Key::Character("z".into()),
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(
        count(&undo_hits),
        1,
        "logical z on the physical Y cap fires"
    );
    assert_eq!(count(&physical_hits), 0, "physical Z chord stays silent");

    write_key(
        &mut app,
        KeyCode::KeyY,
        Key::Character("z".into()),
        ButtonState::Released,
    );
    write_key(
        &mut app,
        KeyCode::KeyZ,
        Key::Character("y".into()),
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(count(&undo_hits), 1, "logical z does not fire on a y label");
    assert_eq!(count(&physical_hits), 1, "physical Z cap fires its chord");
}

#[test]
fn character_chord_matches_produced_character_and_ignores_shift() {
    // Flutter CharacterActivator('?'): the produced character is
    // usually Shift+/ (US); shift itself is not part of the match,
    // while alt/control/meta stay exact (`shortcuts.dart:682-800`).
    let mut app = gesture_test_app();
    app.add_message::<KeyboardInput>();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let question_hits = counter();
    let ctrl_s_hits = counter();
    let question_counter = Arc::clone(&question_hits);
    let ctrl_s_counter = Arc::clone(&ctrl_s_hits);
    let surface = spawn_root(
        &mut app,
        Shortcuts::new()
            .bind_character(CharacterChord::new("?"), "question")
            .bind_character(CharacterChord::new("s").control(), "ctrl-s")
            .action("question", move |_, _| bump(&question_counter))
            .action("ctrl-s", move |_, _| bump(&ctrl_s_counter)),
        None,
    );
    focus_on(&mut app, surface);
    app.update();

    // Shift+/ produces '?' (logical character fallback; no text on
    // this headless message shape).
    write_key(
        &mut app,
        KeyCode::ShiftLeft,
        Key::Shift,
        ButtonState::Pressed,
    );
    app.update();
    write_key(
        &mut app,
        KeyCode::Slash,
        Key::Character("?".into()),
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(count(&question_hits), 1, "shift-produced '?' fires");

    write_key(
        &mut app,
        KeyCode::Slash,
        Key::Character("?".into()),
        ButtonState::Released,
    );
    write_key(
        &mut app,
        KeyCode::ShiftLeft,
        Key::Shift,
        ButtonState::Released,
    );
    app.update();
    // Plain '/' is a different character: no fire.
    write_key(
        &mut app,
        KeyCode::Slash,
        Key::Character("/".into()),
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(
        count(&question_hits),
        1,
        "plain '/' does not fire the '?' chord"
    );

    // Ctrl+S character chord: exact control, no shift.
    write_key(
        &mut app,
        KeyCode::Slash,
        Key::Character("/".into()),
        ButtonState::Released,
    );
    write_key(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Pressed,
    );
    app.update();
    write_key(
        &mut app,
        KeyCode::KeyS,
        Key::Character("s".into()),
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(count(&ctrl_s_hits), 1, "Ctrl+'s' character chord fires");
}
