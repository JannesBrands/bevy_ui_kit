//! WP-22-5/F-03 dispatch-path tests, split from `input_and_gestures`.
//!
//! Covers the `FocusedInput` observer chain (handlers bubble
//! leaf-to-root with `propagate(false)` on `Handled`, shortcuts and
//! overlay escape resolve at the window step, native widgets that
//! consume a key pre-empt the foundation chain) and the polling
//! fallback that stays live without a dispatchable window.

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
use bevy::input::{ButtonState, InputPlugin};
use bevy::input_focus::tab_navigation::{TabGroup, TabNavigationPlugin};
use bevy::input_focus::{InputDispatchPlugin, InputFocus, InputFocusPlugin};
use bevy::prelude::MinimalPlugins;
use bevy::ui_widgets::{Activate, Button as UiButton};
use bevy::window::{PrimaryWindow, Window};
use bevy_ui_foundation::input::{
    CharacterChord, DISMISS_INTENT, FocusKeyFrameState, KeyChord, LogicalKeyChord, Shortcuts,
    TraversalEdgeBehavior,
};
use bevy_ui_foundation::prelude::*;

use super::{bump, count, counter};

/// Full dispatch app with a primary window spawned before the
/// first update (Startup attaches upstream observers to it).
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

fn focus_on(app: &mut App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, bevy::input_focus::FocusCause::Navigated);
}

/// Delivers one raw key message through a full frame: `InputPlugin`
/// folds it into `ButtonInput`, `InputDispatchPlugin` triggers it
/// as `FocusedInput` in `PreUpdate`, and polling readers see it in
/// `Update` — exactly the windowed production shape.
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

fn tap(app: &mut App, window: Entity, key_code: KeyCode, logical_key: Key) {
    send_key(
        app,
        window,
        key_code,
        logical_key.clone(),
        ButtonState::Released,
    );
    send_key(app, window, key_code, logical_key, ButtonState::Pressed);
}

/// WP-22-5/F-03 (Flutter `focus_manager.dart:2366-2391`): on the
/// dispatch bubble the focused leaf's `Handled` stops the parent
/// handler and the root shortcut; `Ignored` lets both run — each
/// press handled exactly once, through the bubble, with the
/// outcome recorded in the shared frame state.
#[test]
fn dispatch_bubble_handler_handled_stops_parent_and_shortcut() {
    let (mut app, window) = dispatch_app();
    assert_eq!(
        app.world().resource::<NativeInputDispatchActive>(),
        &NativeInputDispatchActive(true),
        "dispatch plugin registered: probe latched on"
    );

    let root_hits = counter();
    let root_counter = Arc::clone(&root_hits);
    let leaf_result: Arc<Mutex<KeyEventResult>> = Arc::new(Mutex::new(KeyEventResult::Handled));
    let leaf_sink = Arc::clone(&leaf_result);
    let leaf_calls = counter();
    let leaf_counter = Arc::clone(&leaf_calls);
    let parent_calls = counter();
    let parent_counter = Arc::clone(&parent_calls);

    let mut commands = app.world_mut().commands();
    let root = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&root_counter))
        .spawn_into(&mut commands, None);
    commands
        .entity(root)
        .insert(FocusKeyHandler::new(move |_, event| {
            if event.key_code == KeyCode::KeyS && event.state == ButtonState::Pressed {
                bump(&parent_counter);
            }
            KeyEventResult::Ignored
        }));
    let leaf = commands.spawn(ChildOf(root)).id();
    commands
        .entity(leaf)
        .insert(FocusKeyHandler::new(move |_, event| {
            if event.key_code == KeyCode::KeyS && event.state == ButtonState::Pressed {
                bump(&leaf_counter);
                *leaf_sink.lock().unwrap()
            } else {
                KeyEventResult::Ignored
            }
        }));
    app.world_mut().flush();
    focus_on(&mut app, leaf);
    app.update();

    // Ctrl held (folded from the message stream), then S.
    tap(&mut app, window, KeyCode::ControlLeft, Key::Control);
    tap(&mut app, window, KeyCode::KeyS, Key::Character("s".into()));
    assert_eq!(count(&leaf_calls), 1, "focused handler ran once");
    assert_eq!(
        count(&parent_calls),
        0,
        "Handled stops the bubble before the parent handler"
    );
    assert_eq!(
        count(&root_hits),
        0,
        "Handled suppresses the root shortcut for this key"
    );
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .stops(KeyCode::KeyS),
        "the shared frame state records the handled key"
    );

    // Same press, handler now ignores: parent runs, shortcut fires
    // exactly once (no polling double-handling alongside dispatch).
    *leaf_result.lock().unwrap() = KeyEventResult::Ignored;
    tap(&mut app, window, KeyCode::KeyS, Key::Character("s".into()));
    assert_eq!(count(&leaf_calls), 2);
    assert_eq!(count(&parent_calls), 1, "Ignored bubbles to the parent");
    assert_eq!(count(&root_hits), 1, "shortcut fires exactly once");
    assert!(
        !app.world()
            .resource::<FocusKeyFrameState>()
            .stops(KeyCode::KeyS),
        "the stale handled record is reset per dispatched press"
    );
}

/// WP-22-5/F-03: a native widget that consumes the key on the
/// bubble pre-empts the foundation chain. A focused native
/// `Button` turns Enter into `Activate` with `propagate(false)`
/// upstream, so the root shortcut bound to Enter never fires —
/// the pre-fix polling chain fired it anyway in `Update`.
#[test]
fn dispatch_native_button_consumption_preempts_shortcut() {
    let (mut app, window) = dispatch_app();

    let shortcut_hits = counter();
    let shortcut_counter = Arc::clone(&shortcut_hits);
    let activate_hits = counter();
    let activate_counter = Arc::clone(&activate_hits);
    app.add_observer(move |event: On<Activate>| {
        let _ = event.entity;
        bump(&activate_counter);
    });

    let mut commands = app.world_mut().commands();
    let root = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::Enter), "go")
        .action("go", move |_, _| bump(&shortcut_counter))
        .spawn_into(&mut commands, None);
    let button = commands.spawn((UiButton, ChildOf(root))).id();
    app.world_mut().flush();
    focus_on(&mut app, button);
    app.update();

    tap(&mut app, window, KeyCode::Enter, Key::Enter);
    // Release frame: upstream Button activates on press; one tap
    // (release+press messages) must activate exactly once.
    assert_eq!(count(&activate_hits), 1, "native Button activated");
    assert_eq!(
        count(&shortcut_hits),
        0,
        "consumed Enter never reaches the window-step shortcut"
    );
}

/// WP-22-5/F-03: overlay escape resolves at the window step after
/// handlers and shortcuts — a handled or shortcut-consumed Escape
/// does not dismiss, a plain Escape inside the portal does.
#[test]
fn dispatch_escape_after_handler_and_shortcut() {
    let (mut app, window) = dispatch_app();

    let shortcut_hits = counter();
    let shortcut_counter = Arc::clone(&shortcut_hits);
    let handler_result: Arc<Mutex<KeyEventResult>> = Arc::new(Mutex::new(KeyEventResult::Handled));
    let result_sink = Arc::clone(&handler_result);

    let mut commands = app.world_mut().commands();
    let root = Shortcuts::with_defaults()
        .action(DISMISS_INTENT, move |_, _| bump(&shortcut_counter))
        .spawn_into(&mut commands, None);
    let portal = OverlayPortalBuilder::new().spawn_into(&mut commands, Some(root));
    let leaf = commands.spawn(ChildOf(portal)).id();
    commands
        .entity(leaf)
        .insert(FocusKeyHandler::new(move |_, event| {
            if event.key_code == KeyCode::Escape {
                *result_sink.lock().unwrap()
            } else {
                KeyEventResult::Ignored
            }
        }));
    app.world_mut().flush();
    focus_on(&mut app, leaf);
    app.update();
    assert!(
        app.world().get::<OverlayPortal>(portal).unwrap().open,
        "portal starts open"
    );

    // Handler owns Escape: neither shortcut nor portal sees it.
    tap(&mut app, window, KeyCode::Escape, Key::Escape);
    assert_eq!(count(&shortcut_hits), 0, "Handled stops the shortcut");
    assert!(
        app.world().get::<OverlayPortal>(portal).unwrap().open,
        "Handled Escape does not dismiss the portal"
    );

    // Handler ignores, the dismiss shortcut consumes: still no
    // dismissal (shortcut runs before escape at the window step).
    *handler_result.lock().unwrap() = KeyEventResult::Ignored;
    tap(&mut app, window, KeyCode::Escape, Key::Escape);
    assert_eq!(count(&shortcut_hits), 1, "consuming shortcut ran");
    assert!(
        app.world().get::<OverlayPortal>(portal).unwrap().open,
        "shortcut-consumed Escape does not also dismiss"
    );
}

/// WP-22-5/F-03 plain path: with no handler/shortcut owning the
/// key, Escape dispatched inside an open portal dismisses it in
/// the same frame through the window-step observer.
#[test]
fn dispatch_escape_dismisses_portal_in_focus_chain() {
    let (mut app, window) = dispatch_app();
    let mut commands = app.world_mut().commands();
    let portal = OverlayPortalBuilder::new().spawn_into(&mut commands, None);
    let leaf = commands.spawn(ChildOf(portal)).id();
    app.world_mut().flush();
    focus_on(&mut app, leaf);
    app.update();

    tap(&mut app, window, KeyCode::Escape, Key::Escape);
    assert!(
        !app.world().get::<OverlayPortal>(portal).unwrap().open,
        "plain dispatched Escape closes the portal in the focus chain"
    );
}

/// WP-22-5/F-03 fallback half: dispatch registered but *no*
/// primary window — upstream dispatch cannot target anything, so
/// the polling chain stays the one engine (handler suppresses the
/// shortcut; ignoring lets it fire, exactly once per press).
#[test]
fn polling_fallback_stays_live_without_primary_window() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        InputPlugin,
        InputDispatchPlugin,
        UiFoundationPlugin,
    ));
    app.update();
    assert_eq!(
        app.world().resource::<NativeInputDispatchActive>(),
        &NativeInputDispatchActive(true),
        "probe on, but no window for dispatch to target"
    );

    let root_hits = counter();
    let root_counter = Arc::clone(&root_hits);
    let handler_result: Arc<Mutex<KeyEventResult>> = Arc::new(Mutex::new(KeyEventResult::Handled));
    let result_sink = Arc::clone(&handler_result);
    let handler_calls = counter();
    let handler_counter = Arc::clone(&handler_calls);

    let mut commands = app.world_mut().commands();
    let root = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&root_counter))
        .spawn_into(&mut commands, None);
    let leaf = commands.spawn(ChildOf(root)).id();
    commands
        .entity(leaf)
        .insert(FocusKeyHandler::new(move |_, event| {
            if event.key_code == KeyCode::KeyS && event.state == ButtonState::Pressed {
                bump(&handler_counter);
                *result_sink.lock().unwrap()
            } else {
                KeyEventResult::Ignored
            }
        }));
    app.world_mut().flush();
    focus_on(&mut app, leaf);
    app.update();

    let window = Entity::PLACEHOLDER;
    tap(&mut app, window, KeyCode::ControlLeft, Key::Control);
    tap(&mut app, window, KeyCode::KeyS, Key::Character("s".into()));
    assert_eq!(count(&handler_calls), 1, "polling handler ran once");
    assert_eq!(count(&root_hits), 0, "Handled suppresses the shortcut");

    *handler_result.lock().unwrap() = KeyEventResult::Ignored;
    tap(&mut app, window, KeyCode::KeyS, Key::Character("s".into()));
    assert_eq!(count(&handler_calls), 2);
    assert_eq!(count(&root_hits), 1, "polling shortcut fires once");
}

/// WP-23-3/FOK-03 (dispatch half): on the `FocusedInput` bubble the
/// leaf `ShortcutMap` step runs before the ancestor handler step —
/// Flutter's `Shortcuts` focus node sits in the leaf-to-root chain
/// (`shortcuts.dart:1128-1134`). Pre-WP-23-3 all handlers ran on
/// the bubble first and shortcuts resolved only at the window, so
/// the ancestor `Handled` always won.
#[test]
fn dispatch_leaf_shortcut_beats_ancestor_handler() {
    let (mut app, window) = dispatch_app();

    let ancestor_calls = counter();
    let ancestor_counter = Arc::clone(&ancestor_calls);
    let leaf_hits = counter();
    let leaf_counter = Arc::clone(&leaf_hits);

    let mut commands = app.world_mut().commands();
    let ancestor = commands.spawn_empty().id();
    commands
        .entity(ancestor)
        .insert(FocusKeyHandler::new(move |_, event| {
            if event.key_code == KeyCode::KeyS && event.state == ButtonState::Pressed {
                bump(&ancestor_counter);
            }
            KeyEventResult::Handled
        }));
    let leaf = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&leaf_counter))
        .spawn_into(&mut commands, Some(ancestor));
    app.world_mut().flush();
    focus_on(&mut app, leaf);
    app.update();

    tap(&mut app, window, KeyCode::ControlLeft, Key::Control);
    tap(&mut app, window, KeyCode::KeyS, Key::Character("s".into()));
    assert_eq!(count(&leaf_hits), 1, "the leaf shortcut consumed the key");
    assert_eq!(
        count(&ancestor_calls),
        0,
        "the ancestor handler never ran after leaf consumption"
    );
}

/// WP-23-3/FOK-05 on the dispatch bubble: logical-key and
/// produced-character activators match the layout-resolved event
/// (QWERTZ `z` on the physical Y cap; shift-produced `?`), while
/// the physical chord stays on its own cap.
#[test]
fn dispatch_logical_and_character_activators_match_layout() {
    let (mut app, window) = dispatch_app();

    let undo_hits = counter();
    let physical_hits = counter();
    let question_hits = counter();
    let ctrl_s_hits = counter();
    let undo_counter = Arc::clone(&undo_hits);
    let physical_counter = Arc::clone(&physical_hits);
    let question_counter = Arc::clone(&question_hits);
    let ctrl_s_counter = Arc::clone(&ctrl_s_hits);

    let mut commands = app.world_mut().commands();
    let surface = Shortcuts::new()
        .bind_logical(
            LogicalKeyChord::new(Key::Character("z".into())).control(),
            "undo",
        )
        .bind(KeyChord::new(KeyCode::KeyZ).control(), "physical-z")
        .bind_character(CharacterChord::new("?"), "question")
        .bind_character(CharacterChord::new("s").control(), "ctrl-s")
        .action("undo", move |_, _| bump(&undo_counter))
        .action("physical-z", move |_, _| bump(&physical_counter))
        .action("question", move |_, _| bump(&question_counter))
        .action("ctrl-s", move |_, _| bump(&ctrl_s_counter))
        .spawn_into(&mut commands, None);
    app.world_mut().flush();
    focus_on(&mut app, surface);
    app.update();

    // Ctrl held (folded from the message stream), then the physical
    // Y cap producing logical "z": only the logical chord fires.
    tap(&mut app, window, KeyCode::ControlLeft, Key::Control);
    tap(&mut app, window, KeyCode::KeyY, Key::Character("z".into()));
    assert_eq!(count(&undo_hits), 1, "logical z fired on the Y cap");
    assert_eq!(
        count(&physical_hits),
        0,
        "physical Z chord did not fire on the Y cap"
    );

    // The physical Z cap producing logical "y": only the physical
    // chord fires.
    tap(&mut app, window, KeyCode::KeyZ, Key::Character("y".into()));
    assert_eq!(
        count(&physical_hits),
        1,
        "physical Z chord fired on its cap"
    );
    assert_eq!(count(&undo_hits), 1, "logical z stayed silent on a y label");
    send_key(
        &mut app,
        window,
        KeyCode::KeyZ,
        Key::Character("y".into()),
        ButtonState::Released,
    );
    send_key(
        &mut app,
        window,
        KeyCode::ControlLeft,
        Key::Control,
        ButtonState::Released,
    );

    // Shift+/ producing '?': the character chord fires with Shift
    // held (shift is encoded in the character, not checked).
    tap(&mut app, window, KeyCode::ShiftLeft, Key::Shift);
    tap(&mut app, window, KeyCode::Slash, Key::Character("?".into()));
    assert_eq!(count(&question_hits), 1, "shift-produced '?' fired");
    send_key(
        &mut app,
        window,
        KeyCode::Slash,
        Key::Character("?".into()),
        ButtonState::Released,
    );
    send_key(
        &mut app,
        window,
        KeyCode::ShiftLeft,
        Key::Shift,
        ButtonState::Released,
    );

    // Ctrl+'s' character chord (exact control, via the logical
    // character fallback for the text-less control combination).
    tap(&mut app, window, KeyCode::ControlLeft, Key::Control);
    tap(&mut app, window, KeyCode::KeyS, Key::Character("s".into()));
    assert_eq!(count(&ctrl_s_hits), 1, "Ctrl+'s' character chord fired");
}

/// WP-29-1/FOK-14: without a primary focus (`InputFocus` still on the
/// window) the remembered scope focus is ignored by the focus tree and
/// the window shortcut fallback — Flutter's no-primary-focus ignore
/// (`focus_manager.dart:2331-2334`). Only early global handlers run,
/// fed the remembered scope surface as their dispatch origin.
#[test]
fn dispatch_to_window_without_focus_ignores_shortcut_and_feeds_early_origin() {
    let (mut app, window) = dispatch_app();

    let hits = counter();
    let hits_counter = Arc::clone(&hits);
    let early_origins: Arc<Mutex<Vec<Entity>>> = Arc::new(Mutex::new(Vec::new()));
    let early_sink = Arc::clone(&early_origins);
    app.world_mut()
        .resource_mut::<EarlyKeyEventHandlers>()
        .add(move |origin, _| {
            early_sink.lock().unwrap().push(origin);
            KeyEventResult::Ignored
        });
    let mut commands = app.world_mut().commands();
    let root = Shortcuts::new()
        .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
        .action("save", move |_, _| bump(&hits_counter))
        .spawn_into(&mut commands, None);
    let leaf = FocusSurface::new("win-surface").spawn_into(&mut commands, Some(root));
    app.world_mut().flush();
    app.update();
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(window),
        "upstream defaults focus to the window: dispatch targets it directly"
    );
    // Scope-side focus only (no Update between this and the key
    // dispatch, so the mirror has not published it yet), and both
    // messages in one batch so both dispatches target the window.
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .focus("win-surface");
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::ControlLeft,
        logical_key: Key::Control,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window,
    });
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::KeyS,
        logical_key: Key::Character("s".into()),
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window,
    });
    app.update();
    assert_eq!(
        count(&hits),
        0,
        "without primary focus the window shortcut fallback is ignored"
    );
    assert_eq!(
        *early_origins.lock().unwrap(),
        vec![leaf, leaf],
        "early handlers run with the remembered scope surface origin"
    );
}

/// Full native-tab app: dispatch + tab plugins registered, window
/// spawned before the first update (upstream attaches its tab
/// observer there), foundation plugin on top.
fn native_tab_app() -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        InputPlugin,
        InputFocusPlugin,
        InputDispatchPlugin,
        TabNavigationPlugin,
        UiFoundationPlugin,
    ));
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.update();
    (app, window)
}

/// Two bound surfaces under an explicit non-modal `TabGroup` (so
/// the native engine can gather them), with the given sequential
/// edge policy installed on the scope. Returns the app, window,
/// and the two surface entities (`edge-a` traverses before
/// `edge-b`).
fn edge_app(edge: TraversalEdgeBehavior) -> (App, Entity, Entity, Entity) {
    let (mut app, window) = native_tab_app();
    assert_eq!(
        app.world().resource::<NativeTabNavigationActive>(),
        &NativeTabNavigationActive(true),
        "native tab engine registered: probe latched on"
    );
    let mut commands = app.world_mut().commands();
    // The visible root makes visibility propagation mark the
    // surfaces inherited-visible, which upstream's gather requires
    // (hidden stops are skipped, gatherable gate included).
    let group = commands
        .spawn((
            TabGroup::new(0),
            bevy::camera::visibility::Visibility::Visible,
        ))
        .id();
    let first = FocusSurface::new("edge-a").spawn_into(&mut commands, Some(group));
    let second = FocusSurface::new("edge-b").spawn_into(&mut commands, Some(group));
    // Upstream tab gathering skips hidden subtrees; this headless
    // stack has no visibility propagation to recompute the default
    // hidden `InheritedVisibility`, so mark the subtree visible
    // directly (the existing native-tab tests' device).
    for entity in [group, first, second] {
        commands
            .entity(entity)
            .insert(bevy::camera::visibility::InheritedVisibility::VISIBLE);
    }
    app.world_mut().flush();
    app.update();
    app.update();
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .set_edge_behavior(edge);
    (app, window, first, second)
}

/// WP-23-3/FOK-02: under the native (gatherable) tab engine the
/// scope's sequential edge policy is enforced by the foundation
/// dispatch terminal step — `stop` stays at the edge instead of
/// Bevy's always-wrap, `leave` clears focus, non-edge steps move
/// exactly once, and Flutter's `closedLoop` default still wraps
/// through the native observer.
#[test]
fn native_tab_edge_behaviors_are_enforced_by_dispatch() {
    // stop: Tab at the last stop stays (native would wrap to first).
    let (mut app, window, _first, second) = edge_app(TraversalEdgeBehavior::Stop);
    focus_on(&mut app, second);
    app.update();
    tap(&mut app, window, KeyCode::Tab, Key::Tab);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(second),
        "stop keeps native Tab at the last entry"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("edge-b")
    );

    // stop, non-edge: Tab from the first stop moves exactly once.
    let (mut app, window, first, second) = edge_app(TraversalEdgeBehavior::Stop);
    focus_on(&mut app, first);
    app.update();
    tap(&mut app, window, KeyCode::Tab, Key::Tab);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(second),
        "stop still steps normally before the edge (no double step)"
    );

    // stop, backwards at the first stop: Shift+Tab stays.
    let (mut app, window, first, _second) = edge_app(TraversalEdgeBehavior::Stop);
    focus_on(&mut app, first);
    app.update();
    tap(&mut app, window, KeyCode::ShiftLeft, Key::Shift);
    tap(&mut app, window, KeyCode::Tab, Key::Tab);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(first),
        "stop keeps Shift+Tab at the first entry"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("edge-a")
    );

    // leave: Tab past the last stop clears focus.
    let (mut app, window, _first, second) = edge_app(TraversalEdgeBehavior::Leave);
    focus_on(&mut app, second);
    app.update();
    tap(&mut app, window, KeyCode::Tab, Key::Tab);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        None,
        "leave clears InputFocus past the edge"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        None,
        "leave clears the scope focus past the edge"
    );

    // closedLoop (Flutter default): the native observer wraps.
    let (mut app, window, first, second) = edge_app(TraversalEdgeBehavior::ClosedLoop);
    focus_on(&mut app, second);
    app.update();
    tap(&mut app, window, KeyCode::Tab, Key::Tab);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(first),
        "closedLoop still wraps through the native engine"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("edge-a"),
        "the scope mirror follows the native wrap"
    );
}

/// Spawns a native-only stop with no scope binding (no `FocusId`, no
/// `FocusEntityMap` entry, no `TabGroup` ancestor): `bound_scope_id`
/// cannot resolve it to a scope entry.
fn unbound_stop(app: &mut App) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = commands
        .spawn((
            bevy::input_focus::tab_navigation::TabIndex(0),
            bevy::camera::visibility::InheritedVisibility::VISIBLE,
        ))
        .id();
    app.world_mut().flush();
    entity
}

/// Sends one pressed `Tab` in a single frame batch (no intervening
/// `Update` mirror pass between the test's resource setup and the
/// dispatch, mirroring the window-targeted shape above).
fn press_tab(app: &mut App, window: Entity) {
    send_key(app, window, KeyCode::Tab, Key::Tab, ButtonState::Pressed);
}

/// WP-27-2/FOK-02-rest (Flutter `focus_traversal.dart:612-669`
/// edge behaviors): when the focused entity has no resolvable scope
/// binding, the dispatch terminal step feeds from the scope's
/// `focused_id` instead of the target entity — `stop` at the scope
/// edge stays on the scope's last entry and a non-edge press steps
/// exactly once from it, instead of Bevy's recovery jumping the
/// ungrouped focus into the first gathered stop.
#[test]
fn dispatch_terminal_step_fallback_steps_from_scope_focused_id() {
    // stop at the scope edge: unbound focus, scope on the last entry.
    let (mut app, window, _first, second) = edge_app(TraversalEdgeBehavior::Stop);
    let unbound = unbound_stop(&mut app);
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .focus("edge-b");
    focus_on(&mut app, unbound);
    press_tab(&mut app, window);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(second),
        "fallback keeps Tab at the scope edge (no Bevy recovery wrap)"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("edge-b")
    );
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .traversal_consumed(KeyCode::Tab),
        "the fallback records the key traversal-consumed"
    );

    // stop before the edge: the fallback steps from the scope focus.
    let (mut app, window, first, second) = edge_app(TraversalEdgeBehavior::Stop);
    let unbound = unbound_stop(&mut app);
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .focus("edge-a");
    focus_on(&mut app, unbound);
    press_tab(&mut app, window);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(second),
        "fallback steps exactly once from the scope's focused entry"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("edge-b")
    );
    let _ = first;

    // leave past the scope edge clears instead of wrapping.
    let (mut app, window, _first, _second) = edge_app(TraversalEdgeBehavior::Leave);
    let unbound = unbound_stop(&mut app);
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .focus("edge-b");
    focus_on(&mut app, unbound);
    press_tab(&mut app, window);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        None,
        "leave clears focus past the scope edge (no uncontrolled wrap)"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        None,
        "leave clears the scope focus past the edge"
    );
}

/// WP-27-2/FOK-02-rest: with no bound entry and no scope focus to
/// seed from, a registered non-`closedLoop` scope still owns the
/// press (traversal-consumed, focus stays on the unbound entity)
/// instead of letting Bevy wrap it into a foreign group.
#[test]
fn dispatch_terminal_step_without_seed_marks_tab_consumed() {
    let (mut app, window, _first, _second) = edge_app(TraversalEdgeBehavior::Stop);
    let unbound = unbound_stop(&mut app);
    app.world_mut().resource_mut::<FocusScopeState>().focused = None;
    focus_on(&mut app, unbound);
    press_tab(&mut app, window);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(unbound),
        "no scope seed: Tab stays on the focused entity"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        None,
        "no scope seed: the scope focus is untouched"
    );
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .traversal_consumed(KeyCode::Tab),
        "a registered non-closedLoop scope marks the key traversal-consumed"
    );
}

/// WP-27-2/FOK-02-rest window half: a dispatch targeted straight at
/// the window (no focused entity; `InputFocus` defaults to the
/// window upstream) has no chain step to own `Tab`, so the window
/// observer runs the terminal step from the scope's `focused_id` —
/// the scope edge policy decides instead of Bevy's window observer
/// uncontrolled wrap to the first gathered stop.
#[test]
fn dispatch_to_window_tab_follows_scope_edge() {
    // stop at the scope edge (window focus, scope on the last entry):
    // Bevy alone would land on the first gathered stop.
    let (mut app, window, first, second) = edge_app(TraversalEdgeBehavior::Stop);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(window),
        "no focused entity: dispatch targets the window directly"
    );
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .focus("edge-b");
    press_tab(&mut app, window);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(second),
        "window-direct Tab obeys stop at the scope edge"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("edge-b")
    );
    assert!(
        app.world()
            .resource::<FocusKeyFrameState>()
            .traversal_consumed(KeyCode::Tab),
        "the window terminal step records the key traversal-consumed"
    );
    let _ = first;

    // stop before the edge from the window: exactly one scope step.
    let (mut app, window, _first, second) = edge_app(TraversalEdgeBehavior::Stop);
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .focus("edge-a");
    press_tab(&mut app, window);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(second),
        "window-direct Tab steps once from the scope focus"
    );

    // leave past the scope edge from the window: clears, never wraps.
    let (mut app, window, _first, _second) = edge_app(TraversalEdgeBehavior::Leave);
    app.world_mut()
        .resource_mut::<FocusScopeState>()
        .focus("edge-b");
    press_tab(&mut app, window);
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        None,
        "window-direct Tab obeys leave past the scope edge"
    );
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        None,
        "window-direct leave clears the scope focus"
    );
}
