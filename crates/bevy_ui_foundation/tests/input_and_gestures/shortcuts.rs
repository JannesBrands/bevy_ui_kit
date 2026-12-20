//! `Shortcuts` dispatch tests, split from `input_and_gestures`.
//!
//! Covers the dispatch paths `shortcuts_dispatch_intents_to_actions_
//! overrides_and_listeners` (in `focus_scope.rs`) does not: [`FocusId`]
//! gating against [`FocusScopeState`], ancestor [`Actions`] fallback,
//! nearest-ancestor precedence, exact-modifier chord matching through the
//! live [`ShortcutMap::bind`] / [`ShortcutMap::matching_intent`] APIs, and
//! invoke counts across repeated presses.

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
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::{ButtonInput, ButtonState};
use bevy::input_focus::{FocusCause, InputFocus};
use bevy_ui_foundation::FocusScopeState;
use bevy_ui_foundation::input::{
    ActionInvoked, Actions, DISMISS_INTENT, InvokeOutcome, KeyChord, ShortcutMap, Shortcuts,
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

/// Releases every key in `keys` and clears their press edges, so the next
/// `tap_chord` is a fresh press.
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

/// Builds a stand-alone keyboard with `keys` just pressed.
fn keyboard_with(keys: &[KeyCode]) -> ButtonInput<KeyCode> {
    let mut keyboard = ButtonInput::<KeyCode>::default();
    for key in keys {
        keyboard.press(*key);
    }
    keyboard
}

/// Points Bevy's `InputFocus` at `entity` (WP-10/FOK-03): shortcut
/// dispatch only originates from the focused entity's `ChildOf`
/// chain — there is no global fallback anymore, so dispatch tests
/// focus their surface (or a leaf below it) explicitly.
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

// ── FocusId gating ─────────────────────────────────────────────────────────

#[test]
fn focus_id_gates_dispatch_to_the_focused_surface() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let editor_hits = counter();
    let viewer_hits = counter();
    let editor_counter = Arc::clone(&editor_hits);
    let viewer_counter = Arc::clone(&viewer_hits);
    let mut commands = app.world_mut().commands();
    Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&editor_counter))
        .focus_id("editor")
        .spawn_into(&mut commands, None);
    Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&viewer_counter))
        .focus_id("viewer")
        .spawn_into(&mut commands, None);
    app.world_mut().flush();

    {
        let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
        scope.register("editor");
        scope.register("viewer");
    }

    // Nothing focused: neither gated surface fires.
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&editor_hits), 0, "unfocused editor surface is gated");
    assert_eq!(count(&viewer_hits), 0, "unfocused viewer surface is gated");

    // Focusing the viewer lets only its surface dispatch the same chord.
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .focus("viewer");
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&editor_hits), 0);
    assert_eq!(count(&viewer_hits), 1);

    // Moving focus to the editor swaps which surface answers.
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .focus("editor");
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&editor_hits), 1);
    assert_eq!(count(&viewer_hits), 1, "viewer stopped answering");

    // Blurring gates both again.
    app.world_mut().resource_mut::<FocusScopeState>().blur();
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&editor_hits), 1);
    assert_eq!(count(&viewer_hits), 1);
}

// ── Ancestor dispatch ──────────────────────────────────────────────────────

#[test]
fn ancestor_actions_dispatch_when_the_surface_has_no_action() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let ancestor_hits = counter();
    let listener_hits = counter();
    let seen_entities: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let ancestor_counter = Arc::clone(&ancestor_hits);
    let seen_sink = Arc::clone(&seen_entities);
    let listener_counter = Arc::clone(&listener_hits);

    let mut commands = app.world_mut().commands();
    let parent = Shortcuts::new()
        .action("save", move |entity, _| {
            seen_sink.lock().unwrap().push(entity);
            bump(&ancestor_counter);
        })
        .spawn_into(&mut commands, None);
    let child = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .listen("save", move |_, _| bump(&listener_counter))
        .spawn_into(&mut commands, Some(parent));
    app.world_mut().flush();
    focus_on(&mut app, child);

    // The child surface binds the chord but registers no action; the
    // nearest ancestor `Actions` answers, invoked with the child entity,
    // and the child's listener still runs because the intent was handled.
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&ancestor_hits), 1);
    assert_eq!(*seen_entities.lock().unwrap(), vec![child]);
    assert_eq!(count(&listener_hits), 1);

    // A second press invokes the ancestor exactly once more.
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&ancestor_hits), 2);
    assert_eq!(count(&listener_hits), 2);
    assert_eq!(
        *seen_entities.lock().unwrap(),
        vec![child, child],
        "one ancestor invocation per press, always for the surface entity"
    );
}

#[test]
fn nearest_ancestor_wins_and_dispatch_stops_there() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let grandparent_hits = counter();
    let parent_hits = counter();
    let grandparent_counter = Arc::clone(&grandparent_hits);
    let parent_counter = Arc::clone(&parent_hits);

    let mut commands = app.world_mut().commands();
    let grandparent = Shortcuts::new()
        .action("save", move |_, _| bump(&grandparent_counter))
        .spawn_into(&mut commands, None);
    let parent = Shortcuts::new()
        .action("save", move |_, _| bump(&parent_counter))
        .spawn_into(&mut commands, Some(grandparent));
    let child = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .spawn_into(&mut commands, Some(parent));
    app.world_mut().flush();
    focus_on(&mut app, child);

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&parent_hits), 1, "the nearest ancestor answers");
    assert_eq!(
        count(&grandparent_hits),
        0,
        "dispatch stops at the first hit"
    );

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&parent_hits), 2);
    assert_eq!(count(&grandparent_hits), 0);
}

#[test]
fn unhandled_intent_never_notifies_listeners() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let wrong_intent_hits = counter();
    let listener_hits = counter();
    let wrong_counter = Arc::clone(&wrong_intent_hits);
    let listener_counter = Arc::clone(&listener_hits);

    let mut commands = app.world_mut().commands();
    let parent = Shortcuts::new()
        .action("open", move |_, _| bump(&wrong_counter))
        .spawn_into(&mut commands, None);
    let child = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .listen("save", move |_, _| bump(&listener_counter))
        .spawn_into(&mut commands, Some(parent));
    app.world_mut().flush();
    focus_on(&mut app, child);

    // No surface or ancestor handles "save" (the ancestor only knows
    // "open"), so dispatch handles nothing and listeners stay silent.
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&wrong_intent_hits), 0);
    assert_eq!(
        count(&listener_hits),
        0,
        "listeners run only after an action was invoked"
    );
}

#[test]
fn disabled_surface_blocks_ancestor_dispatch() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let ancestor_hits = counter();
    let child_hits = counter();
    let ancestor_counter = Arc::clone(&ancestor_hits);
    let child_counter = Arc::clone(&child_hits);

    let mut commands = app.world_mut().commands();
    let parent = Shortcuts::new()
        .action("save", move |_, _| bump(&ancestor_counter))
        .spawn_into(&mut commands, None);
    // The child registers the intent but its map is disabled, so the
    // invoke reports FoundDisabled: the walk stops here (WP-9 outcome
    // semantics) instead of falling through to the ancestor handler.
    let child = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&child_counter))
        .enabled(false)
        .spawn_into(&mut commands, Some(parent));
    app.world_mut().flush();
    focus_on(&mut app, child);
    assert!(
        !app.world().get::<Actions>(child).unwrap().enabled,
        "the builder marked the surface's actions disabled"
    );

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(
        count(&child_hits),
        0,
        "the disabled handler itself does not run"
    );
    assert_eq!(
        count(&ancestor_hits),
        0,
        "a disabled surface does not fall through to ancestors"
    );
}

#[test]
fn dispatch_without_a_keyboard_resource_is_a_no_op() {
    // No `ButtonInput<KeyCode>` resource: `handle_shortcuts_system` must
    // simply do nothing (and not panic) on update.
    let mut app = gesture_test_app();
    assert!(
        app.world().get_resource::<ButtonInput<KeyCode>>().is_none(),
        "fixture starts without a keyboard resource"
    );

    let hits = counter();
    let hits_counter = Arc::clone(&hits);
    spawn_root(
        &mut app,
        Shortcuts::new()
            .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
            .action("save", move |_, _| bump(&hits_counter)),
        None,
    );

    app.update();
    app.update();
    assert_eq!(count(&hits), 0);
}

// ── Chord matching through the live map APIs ───────────────────────────────

#[test]
fn shortcut_map_bind_replaces_and_matching_requires_exact_modifiers() {
    let mut map = ShortcutMap::new();
    let ctrl_s = KeyChord::new(KeyCode::KeyS).control();
    map.bind(ctrl_s, "save");
    map.bind(ctrl_s, "save-as");
    assert_eq!(
        map.bindings.len(),
        1,
        "rebinding a chord replaces its intent in place"
    );
    assert_eq!(map.bindings[0].1, "save-as");

    // Exact modifier match: left or right Control both count...
    assert_eq!(
        map.matching_intent(&keyboard_with(&[KeyCode::ControlLeft, KeyCode::KeyS])),
        Some("save-as")
    );
    assert_eq!(
        map.matching_intent(&keyboard_with(&[KeyCode::ControlRight, KeyCode::KeyS])),
        Some("save-as")
    );
    // ...but plain S, extra Shift, or a different key do not match Ctrl+S.
    assert_eq!(map.matching_intent(&keyboard_with(&[KeyCode::KeyS])), None);
    assert_eq!(
        map.matching_intent(&keyboard_with(&[
            KeyCode::ControlLeft,
            KeyCode::ShiftLeft,
            KeyCode::KeyS
        ])),
        None,
        "Ctrl+Shift+S is not Ctrl+S (exact-match semantics)"
    );
    assert_eq!(
        map.matching_intent(&keyboard_with(&[KeyCode::ControlLeft, KeyCode::KeyT])),
        None
    );

    // A separate Shift chord matches only with Shift held.
    let mut shift_map = ShortcutMap::new();
    shift_map.bind(KeyChord::new(KeyCode::KeyS).shift(), "shout");
    assert_eq!(
        shift_map.matching_intent(&keyboard_with(&[KeyCode::ShiftRight, KeyCode::KeyS])),
        Some("shout")
    );
    assert_eq!(
        shift_map.matching_intent(&keyboard_with(&[KeyCode::KeyS])),
        None
    );
}

#[test]
fn chord_matching_fires_on_the_press_edge_only() {
    let chord = KeyChord::new(KeyCode::KeyS).control();
    let mut keyboard = keyboard_with(&[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert!(chord.matches(&keyboard), "the press edge matches");

    keyboard.clear_just_pressed(KeyCode::KeyS);
    assert!(
        !chord.matches(&keyboard),
        "a held key without a fresh press does not match again"
    );
    assert!(
        chord.modifiers_match(&keyboard),
        "the modifier set itself still matches while held"
    );
}

// ── WP-9 dispatch semantics ────────────────────────────────────────────────

#[test]
fn two_unfocused_surfaces_same_chord_fire_no_handler_without_focus() {
    // WP-10/FOK-03: the former single-hit global fallback is gone —
    // without a focused entity a chord dispatches nowhere, even when
    // matching surfaces exist (Flutter ignores keys without a primary
    // focus, `focus_manager.dart:2331-2334`). Focusing one surface
    // makes exactly that surface's handler fire.
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let first_hits = counter();
    let second_hits = counter();
    let first_counter = Arc::clone(&first_hits);
    let second_counter = Arc::clone(&second_hits);
    let mut commands = app.world_mut().commands();
    let first = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&first_counter))
        .spawn_into(&mut commands, None);
    Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&second_counter))
        .spawn_into(&mut commands, None);
    app.world_mut().flush();

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(
        count(&first_hits) + count(&second_hits),
        0,
        "no focus: no shortcut fires, matching surfaces notwithstanding"
    );

    focus_on(&mut app, first);
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&first_hits), 1, "the focused surface answers");
    assert_eq!(count(&second_hits), 0, "the unfocused sibling stays silent");
}

#[test]
fn focused_child_surface_beats_ancestor() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let parent_hits = counter();
    let child_hits = counter();
    let parent_counter = Arc::clone(&parent_hits);
    let child_counter = Arc::clone(&child_hits);
    let mut commands = app.world_mut().commands();
    let parent = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&parent_counter))
        .spawn_into(&mut commands, None);
    let child = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&child_counter))
        .spawn_into(&mut commands, Some(parent));
    let leaf = commands.spawn(ChildOf(child)).id();
    app.world_mut().flush();

    // InputFocus sits on a leaf below the child surface: the walk finds
    // the child surface first and stops there.
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(leaf, FocusCause::Navigated);
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&child_hits), 1, "focused child surface answers");
    assert_eq!(count(&parent_hits), 0, "ancestor does not also fire");
}

#[test]
fn disabled_intent_predicate_stops_the_walk() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let ancestor_hits = counter();
    let child_hits = counter();
    let ancestor_counter = Arc::clone(&ancestor_hits);
    let child_counter = Arc::clone(&child_hits);
    let mut commands = app.world_mut().commands();
    let parent = Shortcuts::new()
        .action("save", move |_, _| bump(&ancestor_counter))
        .spawn_into(&mut commands, None);
    let child = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action_outcome(
            "save",
            move |_, _| bump(&child_counter),
            |_| false,
            |_| true,
        )
        .spawn_into(&mut commands, Some(parent));
    app.world_mut().flush();
    focus_on(&mut app, child);

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&child_hits), 0, "disabled handler does not run");
    assert_eq!(
        count(&ancestor_hits),
        0,
        "FoundDisabled stops the walk before the ancestor"
    );
}

#[test]
fn consumes_key_false_continues_chain_and_fires_listeners() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let parent_hits = counter();
    let child_hits = counter();
    let parent_listener_hits = counter();
    let child_listener_hits = counter();
    let parent_counter = Arc::clone(&parent_hits);
    let child_counter = Arc::clone(&child_hits);
    let parent_listener_counter = Arc::clone(&parent_listener_hits);
    let child_listener_counter = Arc::clone(&child_listener_hits);
    let mut commands = app.world_mut().commands();
    let parent = Shortcuts::new()
        .action("save", move |_, _| bump(&parent_counter))
        .listen("save", move |_, _| bump(&parent_listener_counter))
        .spawn_into(&mut commands, None);
    let child = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action_outcome(
            "save",
            move |_, _| bump(&child_counter),
            |_| true,
            |_| false,
        )
        .listen("save", move |_, _| bump(&child_listener_counter))
        .spawn_into(&mut commands, Some(parent));
    app.world_mut().flush();
    focus_on(&mut app, child);

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&child_hits), 1, "non-consuming child handler ran");
    assert_eq!(count(&parent_hits), 1, "chain continued to the ancestor");
    assert_eq!(count(&child_listener_hits), 1, "surface listener fired");
    assert_eq!(
        count(&parent_listener_hits),
        1,
        "owning-entity listener fired"
    );
}

#[test]
fn direct_invoke_reports_outcomes_and_triggers_action_invoked() {
    let mut app = gesture_test_app();
    let events: Arc<Mutex<Vec<(Entity, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.add_observer(move |trigger: On<ActionInvoked>| {
        let event = trigger.event();
        sink.lock()
            .unwrap()
            .push((event.entity, event.intent.clone()));
    });

    let ok_hits = counter();
    let off_hits = counter();
    let pass_hits = counter();
    let ok_counter = Arc::clone(&ok_hits);
    let off_counter = Arc::clone(&off_hits);
    let pass_counter = Arc::clone(&pass_hits);
    let entity = spawn_root(
        &mut app,
        Shortcuts::new()
            .action("ok", move |_, _| bump(&ok_counter))
            .action_outcome("off", move |_, _| bump(&off_counter), |_| false, |_| true)
            .action_outcome("pass", move |_, _| bump(&pass_counter), |_| true, |_| false),
        None,
    );
    let actions = app.world().get::<Actions>(entity).unwrap().clone();
    assert!(actions.is_enabled("ok", entity));
    assert!(!actions.is_enabled("off", entity));
    assert!(actions.consumes_key("ok", entity));
    assert!(!actions.consumes_key("pass", entity));

    let invoke = |app: &mut App, intent: &str| {
        let mut commands = app.world_mut().commands();
        let outcome = actions.invoke(intent, entity, &mut commands);
        app.world_mut().flush();
        outcome
    };
    assert_eq!(invoke(&mut app, "ok"), InvokeOutcome::Invoked);
    assert_eq!(count(&ok_hits), 1);
    assert_eq!(invoke(&mut app, "missing"), InvokeOutcome::NotFound);
    assert_eq!(invoke(&mut app, "off"), InvokeOutcome::FoundDisabled);
    assert_eq!(count(&off_hits), 0);
    assert_eq!(invoke(&mut app, "pass"), InvokeOutcome::InvokedNotConsumed);
    assert_eq!(count(&pass_hits), 1);
    assert_eq!(
        *events.lock().unwrap(),
        vec![(entity, "ok".to_owned()), (entity, "pass".to_owned()),],
        "only successful invokes trigger ActionInvoked, on the owner"
    );
}

#[test]
fn dispatch_action_invoked_targets_the_owning_ancestor() {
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

    let hits = counter();
    let counter_clone = Arc::clone(&hits);
    let mut commands = app.world_mut().commands();
    let parent = Shortcuts::new()
        .action("save", move |_, _| bump(&counter_clone))
        .spawn_into(&mut commands, None);
    let child = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .spawn_into(&mut commands, Some(parent));
    app.world_mut().flush();
    focus_on(&mut app, child);

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&hits), 1);
    assert_eq!(
        *events.lock().unwrap(),
        vec![(parent, "save".to_owned())],
        "ancestor hit triggers ActionInvoked on the owning ancestor exactly once"
    );
}

#[test]
fn repeat_keys_fire_only_with_include_repeats() {
    let mut app = gesture_test_app();
    app.add_message::<KeyboardInput>();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let plain_hits = counter();
    let repeat_hits = counter();
    let plain_counter = Arc::clone(&plain_hits);
    let repeat_counter = Arc::clone(&repeat_hits);
    let mut commands = app.world_mut().commands();
    let plain_surface = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyR), "plain")
        .action("plain", move |_, _| bump(&plain_counter))
        .spawn_into(&mut commands, None);
    let repeat_surface = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyT).include_repeats(true), "repeat")
        .action("repeat", move |_, _| bump(&repeat_counter))
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    focus_on(&mut app, plain_surface);
    assert!(!KeyChord::new(KeyCode::KeyR).include_repeats);
    // Prime the repeat reader so its cursor is initialized.
    app.update();

    let write_repeat = |app: &mut App, key: KeyCode| {
        app.world_mut().write_message(KeyboardInput {
            key_code: key,
            logical_key: Key::Character("r".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: true,
            window: Entity::PLACEHOLDER,
        });
    };

    // Repeat-only frame for the plain chord: even though ButtonInput
    // reports a press edge for repeats, the chord must not fire.
    press_keys(&mut app, &[KeyCode::KeyR]);
    write_repeat(&mut app, KeyCode::KeyR);
    app.update();
    assert_eq!(
        count(&plain_hits),
        0,
        "repeat does not fire without the flag"
    );
    release_keys(&mut app, &[KeyCode::KeyR]);

    // Fresh press fires the plain chord exactly once.
    tap_chord(&mut app, &[KeyCode::KeyR]);
    assert_eq!(count(&plain_hits), 1);

    // Repeat-only frame (no press edge in ButtonInput) fires the
    // repeat-enabled chord via the KeyboardInput reader.
    focus_on(&mut app, repeat_surface);
    press_keys(&mut app, &[KeyCode::KeyT]);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear_just_pressed(KeyCode::KeyT);
    write_repeat(&mut app, KeyCode::KeyT);
    app.update();
    assert_eq!(count(&repeat_hits), 1, "repeat fires with the flag set");
    release_keys(&mut app, &[KeyCode::KeyT]);
}

#[test]
fn with_defaults_binds_escape_and_page_keys_only_when_opted_in() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let plain_hits = counter();
    let plain_counter = Arc::clone(&plain_hits);
    let plain_surface = spawn_root(
        &mut app,
        Shortcuts::new().action(DISMISS_INTENT, move |_, _| bump(&plain_counter)),
        None,
    );
    focus_on(&mut app, plain_surface);
    tap_chord(&mut app, &[KeyCode::Escape]);
    assert_eq!(count(&plain_hits), 0, "new() binds nothing implicitly");

    let dismiss_hits = counter();
    let dismiss_counter = Arc::clone(&dismiss_hits);
    let dismiss_surface = spawn_root(
        &mut app,
        Shortcuts::with_defaults().action(DISMISS_INTENT, move |_, _| bump(&dismiss_counter)),
        None,
    );
    focus_on(&mut app, dismiss_surface);
    tap_chord(&mut app, &[KeyCode::Escape]);
    assert_eq!(count(&dismiss_hits), 1, "Escape maps to the dismiss intent");
    // PageDown is bound too; with no handler registered it is a clean miss.
    tap_chord(&mut app, &[KeyCode::PageDown]);
    assert_eq!(count(&dismiss_hits), 1);
}

#[test]
fn focus_key_handler_handled_suppresses_root_shortcut_ignored_lets_it_fire() {
    // WP-10/FOK-03 (Flutter `onKeyEvent`, `focus_manager.dart:73-111`):
    // a `Handled` from the focused entity's `FocusKeyHandler` stops
    // the key before shortcut dispatch, so a root shortcut never sees
    // it; `Ignored` propagates and the root shortcut answers.
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let root_hits = counter();
    let root_counter = Arc::clone(&root_hits);
    let handler_result: Arc<Mutex<KeyEventResult>> = Arc::new(Mutex::new(KeyEventResult::Handled));
    let handler_calls = counter();
    let handler_counter = Arc::clone(&handler_calls);
    let result_sink = Arc::clone(&handler_result);

    let mut commands = app.world_mut().commands();
    let root = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&root_counter))
        .spawn_into(&mut commands, None);
    let leaf = commands.spawn(ChildOf(root)).id();
    commands
        .entity(leaf)
        .insert(FocusKeyHandler::new(move |_, event| {
            if event.key_code == KeyCode::KeyS {
                bump(&handler_counter);
                *result_sink.lock().unwrap()
            } else {
                KeyEventResult::Ignored
            }
        }));
    app.world_mut().flush();
    focus_on(&mut app, leaf);

    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&handler_calls), 1, "the focused handler ran");
    assert_eq!(
        count(&root_hits),
        0,
        "Handled suppresses the root shortcut for this key"
    );

    *handler_result.lock().unwrap() = KeyEventResult::Ignored;
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&handler_calls), 2, "the handler ran again");
    assert_eq!(
        count(&root_hits),
        1,
        "Ignored propagates: the root shortcut now answers"
    );
}

// ── FOK-05: modifiers from the message stream, not only the snapshot ───────

/// Writes one `KeyboardInput` message (the message-only delivery shape:
/// no `ButtonInput` press edge accompanies it).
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

/// Builds a message-only app (no `InputPlugin`, hence no maintained
/// `ButtonInput<KeyCode>` snapshot unless `with_unfed_keyboard` inserts
/// an empty one) with a focused Ctrl+S / Super+T surface.
fn message_only_shortcut_app(
    with_unfed_keyboard: bool,
) -> (
    App,
    Arc<std::sync::atomic::AtomicU32>,
    Arc<std::sync::atomic::AtomicU32>,
) {
    let mut app = gesture_test_app();
    app.add_message::<KeyboardInput>();
    if with_unfed_keyboard {
        // Present but never fed: the snapshot alone would read NONE for
        // every frame (the pre-FOK-05 behavior merged here).
        app.insert_resource(ButtonInput::<KeyCode>::default());
    }
    let save_hits = counter();
    let meta_hits = counter();
    let save_counter = Arc::clone(&save_hits);
    let meta_counter = Arc::clone(&meta_hits);
    let surface = spawn_root(
        &mut app,
        Shortcuts::new()
            .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
            .bind(KeyChord::new(KeyCode::KeyT).super_key(), "meta-t")
            .action("save", move |_, _| bump(&save_counter))
            .action("meta-t", move |_, _| bump(&meta_counter)),
        None,
    );
    focus_on(&mut app, surface);
    app.update();
    (app, save_hits, meta_hits)
}

#[test]
fn message_only_modifiers_match_ctrl_and_super_across_frames() {
    // WP-21-1/FOK-05 (`shortcuts.dart:576-580`): the held-modifier state
    // comes from the `KeyboardInput` stream itself, so a modifier
    // pressed in an earlier frame (no snapshot resource at all) still
    // counts — and its release message clears it.
    let (mut app, save_hits, meta_hits) = message_only_shortcut_app(false);
    assert!(
        app.world().get_resource::<ButtonInput<KeyCode>>().is_none(),
        "message-only host: no keyboard snapshot resource"
    );

    write_key(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(count(&save_hits), 0, "modifier alone fires nothing");
    write_key(
        &mut app,
        KeyCode::KeyS,
        Key::Character("s".into()),
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(count(&save_hits), 1, "Ctrl held from the previous frame");

    write_key(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Released,
    );
    app.update();
    write_key(
        &mut app,
        KeyCode::KeyS,
        Key::Character("s".into()),
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(count(&save_hits), 1, "release message clears Ctrl");

    write_key(
        &mut app,
        KeyCode::SuperLeft,
        Key::Super,
        ButtonState::Pressed,
    );
    app.update();
    write_key(
        &mut app,
        KeyCode::KeyT,
        Key::Character("t".into()),
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(count(&meta_hits), 1, "Super held from the previous frame");
}

#[test]
fn message_only_modifiers_win_over_an_unfed_keyboard_snapshot() {
    // Same delivery, but a present-but-unfed `ButtonInput` resource
    // (snapshot reads NONE every frame) must not shadow the folded
    // message state.
    let (mut app, save_hits, _) = message_only_shortcut_app(true);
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
    assert_eq!(count(&save_hits), 1);
}

#[test]
fn same_frame_press_then_release_keeps_per_event_modifiers() {
    // Per-event state, not the end-of-frame snapshot: Ctrl press, S
    // press, Ctrl release in one batch — S still saw Ctrl held, and
    // the release leaves nothing tracked for the next frame.
    let (mut app, save_hits, _) = message_only_shortcut_app(false);
    write_key(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Pressed,
    );
    write_key(
        &mut app,
        KeyCode::KeyS,
        Key::Character("s".into()),
        ButtonState::Pressed,
    );
    write_key(
        &mut app,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Released,
    );
    app.update();
    assert_eq!(count(&save_hits), 1, "S was pressed while Ctrl was held");
    write_key(
        &mut app,
        KeyCode::KeyS,
        Key::Character("s".into()),
        ButtonState::Pressed,
    );
    app.update();
    assert_eq!(count(&save_hits), 1, "the release cleared the fold");
}

#[test]
fn snapshot_only_release_does_not_resurrect_tracked_modifiers() {
    // The snapshot-driven shape (resource presses, no messages) stays
    // authoritative in message-free frames: releasing through the
    // resource must not leave a stale tracked Ctrl behind.
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());
    let hits = counter();
    let hits_counter = Arc::clone(&hits);
    let surface = spawn_root(
        &mut app,
        Shortcuts::new()
            .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
            .action("save", move |_, _| bump(&hits_counter)),
        None,
    );
    focus_on(&mut app, surface);
    tap_chord(&mut app, &[KeyCode::ControlLeft, KeyCode::KeyS]);
    assert_eq!(count(&hits), 1);
    press_keys(&mut app, &[KeyCode::KeyS]);
    app.update();
    assert_eq!(count(&hits), 1, "plain S after resource release misses");
    release_keys(&mut app, &[KeyCode::KeyS]);
}
