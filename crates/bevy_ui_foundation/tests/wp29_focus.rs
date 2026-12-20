//! WP-29-1 FOK-14: all button states reach `FocusKeyHandler`, global
//! early/late handler resources wrap the focus tree, and unfocused
//! dispatch ignores the remembered scope focus.
//!
//! Flutter references: `FocusManager.handleKeyMessage`
//! (`widgets/focus_manager.dart:2331-2415`) and
//! `addEarlyKeyEventHandler`/`addLateKeyEventHandler` (`:1818-1905`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::str_to_string,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::float_cmp
)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::{ButtonState, InputPlugin};
use bevy::input_focus::{InputDispatchPlugin, InputFocus, InputFocusPlugin};
use bevy::prelude::MinimalPlugins;
use bevy::window::{PrimaryWindow, Window};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{
    EarlyKeyEventHandlers, FocusEntityMap, FocusId, FocusKeyFrameState, FocusKeyHandler,
    FocusScopeState, KeyEventResult, LateKeyEventHandlers, handle_focus_keys_system,
};

fn counter() -> Arc<AtomicU32> {
    Arc::new(AtomicU32::new(0))
}

fn dispatch_app() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        InputPlugin,
        InputFocusPlugin,
        InputDispatchPlugin,
        UiFoundationPlugin,
    ));
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.update();
    (app, window)
}

fn polling_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        InputPlugin,
        InputFocusPlugin,
        InputDispatchPlugin,
        UiFoundationPlugin,
    ));
    app.update();
    app
}

fn focus_on(app: &mut App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, bevy::input_focus::FocusCause::Navigated);
}

fn send_key(
    app: &mut App,
    window: Entity,
    key_code: KeyCode,
    logical_key: Key,
    state: ButtonState,
) {
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key,
        state,
        text: None,
        repeat: false,
        window,
    });
    app.update();
}

const fn state_key(event: &KeyboardInput) -> (ButtonState, KeyCode, bool) {
    (event.state, event.key_code, event.repeat)
}

#[test]
fn focus_key_handlers_see_press_and_release_on_dispatch_and_polling() {
    // Native FocusedInput bubble path.
    let (mut app, window) = dispatch_app();
    let seen: Arc<Mutex<Vec<(ButtonState, KeyCode, bool)>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_sink = Arc::clone(&seen);
    let shortcut_hits = counter();
    let shortcut_counter = Arc::clone(&shortcut_hits);
    let mut commands = app.world_mut().commands();
    let root = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS), "fire")
        .action("fire", move |_, _| {
            shortcut_counter.fetch_add(1, Ordering::SeqCst);
        })
        .spawn_into(&mut commands, None);
    let leaf = commands.spawn(ChildOf(root)).id();
    commands
        .entity(leaf)
        .insert(FocusKeyHandler::new(move |_, event| {
            seen_sink.lock().unwrap().push(state_key(event));
            KeyEventResult::Ignored
        }));
    app.world_mut().flush();
    focus_on(&mut app, leaf);
    app.update();

    send_key(
        &mut app,
        window,
        KeyCode::KeyS,
        Key::Character("s".into()),
        ButtonState::Pressed,
    );
    send_key(
        &mut app,
        window,
        KeyCode::KeyS,
        Key::Character("s".into()),
        ButtonState::Released,
    );
    assert_eq!(
        *seen.lock().unwrap(),
        vec![
            (ButtonState::Pressed, KeyCode::KeyS, false),
            (ButtonState::Released, KeyCode::KeyS, false),
        ],
        "the dispatch bubble delivers both states to FocusKeyHandler"
    );
    assert_eq!(
        shortcut_hits.load(Ordering::SeqCst),
        1,
        "shortcut fires on press only"
    );

    // Polling fallback (no primary window: dispatch probe cannot target).
    let mut app = polling_app();
    let seen: Arc<Mutex<Vec<(ButtonState, KeyCode, bool)>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_sink = Arc::clone(&seen);
    let shortcut_hits = counter();
    let shortcut_counter = Arc::clone(&shortcut_hits);
    let mut commands = app.world_mut().commands();
    let root = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS), "fire")
        .action("fire", move |_, _| {
            shortcut_counter.fetch_add(1, Ordering::SeqCst);
        })
        .spawn_into(&mut commands, None);
    let leaf = commands.spawn(ChildOf(root)).id();
    commands
        .entity(leaf)
        .insert(FocusKeyHandler::new(move |_, event| {
            seen_sink.lock().unwrap().push(state_key(event));
            KeyEventResult::Ignored
        }));
    app.world_mut().flush();
    focus_on(&mut app, leaf);
    app.update();

    let placeholder = Entity::PLACEHOLDER;
    send_key(
        &mut app,
        placeholder,
        KeyCode::KeyS,
        Key::Character("s".into()),
        ButtonState::Pressed,
    );
    send_key(
        &mut app,
        placeholder,
        KeyCode::KeyS,
        Key::Character("s".into()),
        ButtonState::Released,
    );
    assert_eq!(
        *seen.lock().unwrap(),
        vec![
            (ButtonState::Pressed, KeyCode::KeyS, false),
            (ButtonState::Released, KeyCode::KeyS, false),
        ],
        "the polling fallback delivers both states to FocusKeyHandler"
    );
    assert_eq!(
        shortcut_hits.load(Ordering::SeqCst),
        1,
        "polling shortcut fires on press only"
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HandlerResult {
    Ignored,
    Handled,
    Skip,
}

impl HandlerResult {
    const fn into_key_result(self) -> KeyEventResult {
        match self {
            Self::Ignored => KeyEventResult::Ignored,
            Self::Handled => KeyEventResult::Handled,
            Self::Skip => KeyEventResult::SkipRemainingHandlers,
        }
    }
}

#[test]
fn early_and_late_handlers_wrap_the_focus_tree_and_obey_stops() {
    let (mut app, window) = dispatch_app();
    let log: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
    let early_result = Arc::new(Mutex::new(HandlerResult::Ignored));
    let late_result = Arc::new(Mutex::new(HandlerResult::Ignored));
    let leaf_result = Arc::new(Mutex::new(HandlerResult::Ignored));

    let early_log = Arc::clone(&log);
    let early_sink = Arc::clone(&early_result);
    app.world_mut()
        .resource_mut::<EarlyKeyEventHandlers>()
        .add(move |_, _| {
            early_log.lock().unwrap().push("early");
            early_sink.lock().unwrap().into_key_result()
        });
    let late_log = Arc::clone(&log);
    let late_sink = Arc::clone(&late_result);
    app.world_mut()
        .resource_mut::<LateKeyEventHandlers>()
        .add(move |_, _| {
            late_log.lock().unwrap().push("late");
            late_sink.lock().unwrap().into_key_result()
        });

    let leaf_log = Arc::clone(&log);
    let parent_log = Arc::clone(&log);
    let leaf_sink = Arc::clone(&leaf_result);
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn_empty().id();
    commands
        .entity(parent)
        .insert(FocusKeyHandler::new(move |_, _| {
            parent_log.lock().unwrap().push("parent");
            KeyEventResult::Ignored
        }));
    let leaf = commands.spawn(ChildOf(parent)).id();
    commands
        .entity(leaf)
        .insert(FocusKeyHandler::new(move |_, _| {
            leaf_log.lock().unwrap().push("leaf");
            leaf_sink.lock().unwrap().into_key_result()
        }));
    app.world_mut().flush();
    focus_on(&mut app, leaf);
    app.update();

    // Unhandled: early -> focus chain leaf-to-root -> late.
    send_key(
        &mut app,
        window,
        KeyCode::KeyQ,
        Key::Character("q".into()),
        ButtonState::Pressed,
    );
    assert_eq!(
        *log.lock().unwrap(),
        vec!["early", "leaf", "parent", "late"]
    );

    // Early Handled suppresses the focus tree, late handlers, and marks
    // the key stopped for shortcut/escape consumers.
    log.lock().unwrap().clear();
    *early_result.lock().unwrap() = HandlerResult::Handled;
    send_key(
        &mut app,
        window,
        KeyCode::KeyW,
        Key::Character("w".into()),
        ButtonState::Pressed,
    );
    assert_eq!(*log.lock().unwrap(), vec!["early"]);
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .stops(KeyCode::KeyW)
    );

    // Early SkipRemainingHandlers likewise stops the remaining handlers.
    log.lock().unwrap().clear();
    *early_result.lock().unwrap() = HandlerResult::Skip;
    send_key(
        &mut app,
        window,
        KeyCode::KeyR,
        Key::Character("r".into()),
        ButtonState::Pressed,
    );
    assert_eq!(*log.lock().unwrap(), vec!["early"]);
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .stops(KeyCode::KeyR)
    );

    // Focus-tree Handled suppresses parent handlers and late handlers.
    log.lock().unwrap().clear();
    *early_result.lock().unwrap() = HandlerResult::Ignored;
    *leaf_result.lock().unwrap() = HandlerResult::Handled;
    send_key(
        &mut app,
        window,
        KeyCode::KeyE,
        Key::Character("e".into()),
        ButtonState::Pressed,
    );
    assert_eq!(*log.lock().unwrap(), vec!["early", "leaf"]);
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .stops(KeyCode::KeyE)
    );

    // Late Handled after an ignored focus tree marks the key stopped.
    log.lock().unwrap().clear();
    *leaf_result.lock().unwrap() = HandlerResult::Ignored;
    *late_result.lock().unwrap() = HandlerResult::Handled;
    send_key(
        &mut app,
        window,
        KeyCode::KeyT,
        Key::Character("t".into()),
        ButtonState::Pressed,
    );
    assert_eq!(
        *log.lock().unwrap(),
        vec!["early", "leaf", "parent", "late"]
    );
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .stops(KeyCode::KeyT)
    );
}

#[test]
fn unfocused_dispatch_runs_early_with_remembered_origin_and_skips_focus_tree_and_late() {
    // Legacy standalone polling path: without InputFocus the remembered
    // scope focus is not a focus-tree target; only early handlers run,
    // fed the remembered surface entity, and late handlers stay silent.
    let early_origins: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let early_sink = Arc::clone(&early_origins);
    let late_calls = counter();
    let late_counter = Arc::clone(&late_calls);
    let focus_calls = counter();
    let focus_counter = Arc::clone(&focus_calls);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_message::<KeyboardInput>();
    app.init_resource::<InputFocus>();
    app.insert_resource(bevy::input::ButtonInput::<KeyCode>::default());
    app.init_resource::<FocusScopeState>();
    app.init_resource::<FocusEntityMap>();
    app.init_resource::<EarlyKeyEventHandlers>();
    app.init_resource::<LateKeyEventHandlers>();
    app.add_systems(bevy::app::Update, handle_focus_keys_system);
    app.world_mut()
        .resource_mut::<EarlyKeyEventHandlers>()
        .add(move |origin, _| {
            early_sink.lock().unwrap().push(origin);
            KeyEventResult::Ignored
        });
    app.world_mut()
        .resource_mut::<LateKeyEventHandlers>()
        .add(move |_, _| {
            late_counter.fetch_add(1, Ordering::SeqCst);
            KeyEventResult::Ignored
        });
    let surface = app.world_mut().spawn(FocusId::new("editor")).id();
    {
        let mut commands = app.world_mut().commands();
        commands
            .entity(surface)
            .insert(FocusKeyHandler::new(move |_, _| {
                focus_counter.fetch_add(1, Ordering::SeqCst);
                KeyEventResult::Ignored
            }));
    }
    app.world_mut().flush();
    {
        let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
        scope.register("editor");
        assert!(scope.focus("editor"));
    }
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::KeyS,
        logical_key: Key::Character("s".into()),
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.update();
    assert_eq!(*early_origins.lock().unwrap(), vec![surface]);
    assert_eq!(
        focus_calls.load(Ordering::SeqCst),
        0,
        "remembered scope focus stays out of the focus-tree dispatch"
    );
    assert_eq!(
        late_calls.load(Ordering::SeqCst),
        0,
        "late handlers are skipped without a primary focus"
    );
}
