//! Focus scope tests, split from `input_and_gestures`.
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
    clippy::assert_is_empty,
    deprecated
)]

use bevy::app::App;
use bevy::ecs::hierarchy::ChildOf;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy_ui_foundation::FocusScopeState;
use bevy_ui_foundation::input::{
    ActionDispatcher, Actions, KeyChord, ShortcutMap, Shortcuts, TraversalEdgeBehavior,
    UnfocusDisposition,
};
use bevy_ui_foundation::prelude::*;
use std::sync::{Arc, Mutex};

use super::common::{gesture_test_app, test_app};
use super::{bump, count, counter};

fn press_tab(app: &mut App, shift: bool) {
    let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    if shift {
        keyboard.press(KeyCode::ShiftLeft);
    }
    keyboard.press(KeyCode::Tab);
}

fn release_tab(app: &mut App) {
    let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keyboard.release(KeyCode::Tab);
    keyboard.release(KeyCode::ShiftLeft);
    keyboard.clear_just_pressed(KeyCode::Tab);
}

#[test]
fn tab_and_shift_tab_traverse_focus_scope() {
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());
    {
        let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
        scope.register("name");
        scope.register("email");
        scope.register("submit");
    }

    press_tab(&mut app, false);
    app.update();
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("name")
    );
    release_tab(&mut app);

    press_tab(&mut app, false);
    app.update();
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("email")
    );
    release_tab(&mut app);

    press_tab(&mut app, true);
    app.update();
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("name"),
        "Shift+Tab must move backwards"
    );
    release_tab(&mut app);

    // Backwards from the first entry wraps to the last one.
    press_tab(&mut app, true);
    app.update();
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("submit")
    );
}

// ── Focus traversal parity ─────────────────────────────────────────────────

#[test]
fn focus_scope_skips_and_edge_behavior_match_flutter() {
    let mut scope = FocusScopeState::new();
    scope.register("a");
    scope.register("b");
    scope.register("c");
    scope.register_skipped("b");

    assert_eq!(scope.traversal_ids(), vec!["a", "c"]);
    assert_eq!(scope.focus_next(), Some("a"));
    assert_eq!(scope.focus_next(), Some("c"));
    assert_eq!(scope.focus_next(), Some("a"), "closedLoop wraps");
    assert_eq!(scope.focus_prev(), Some("c"));

    // skipTraversal still allows explicit focus.
    assert!(scope.focus("b"));
    assert_eq!(scope.focused_id(), Some("b"));

    scope.set_edge_behavior(TraversalEdgeBehavior::Stop);
    assert!(scope.focus("c"));
    assert_eq!(
        scope.focus_next(),
        Some("c"),
        "stop keeps focus at the edge"
    );

    scope.set_edge_behavior(TraversalEdgeBehavior::Leave);
    assert_eq!(scope.focus_next(), None, "leave clears focus at the edge");
    assert_eq!(scope.focused_id(), None);

    // FocusTraversalOrder parity: reorder without losing entries.
    scope.set_order(&["c", "a"]);
    assert_eq!(scope.order, vec!["c", "a", "b"]);
    assert_eq!(scope.focus_first(), Some("c"));
    assert_eq!(scope.focus_last(), Some("a"));
    assert!(scope.set_skip_traversal("b", false));
    assert_eq!(scope.traversal_ids(), vec!["c", "a", "b"]);
    assert!(!scope.set_skip_traversal("missing", true));
}

#[test]
fn focus_scope_models_tree_focusability_and_unfocus_dispositions() {
    let mut scope = FocusScopeState::new();
    scope.register_child("field", "panel");
    scope.register_child("submit", "panel");
    scope.register_child("panel", "form");
    scope.register("other");

    assert_eq!(scope.parent_of("field"), Some("panel"));
    assert_eq!(scope.ancestors("field"), vec!["panel", "form"]);

    // hasFocus covers ancestors; hasPrimaryFocus only the focused node.
    assert!(scope.focus("field"));
    assert!(scope.has_focus("field"));
    assert!(scope.has_focus("panel"));
    assert!(scope.has_focus("form"));
    assert!(scope.is_focused("field"));
    assert!(!scope.is_focused("panel"));

    // canRequestFocus=false removes a node from traversal and focus().
    assert!(scope.set_can_request_focus("submit", false));
    assert!(!scope.can_request_focus("submit"));
    assert!(!scope.focus("submit"));
    assert!(!scope.traversal_ids().contains(&"submit"));

    // descendantsAreFocusable=false excludes the whole subtree, but not the
    // node itself. It also unfocuses the focused descendant (WP-8 setter
    // semantics): with no previously focused child inside `panel`,
    // `previouslyFocusedChild` falls back to the enclosing scope itself
    // (WP-10/FOK-04; Flutter `focus_manager.dart:946-956,1508-1524` —
    // the scope's `_doRequestFocus(findFirstFocus: true)` with no usable
    // `focusedChild` lands on the scope), not to a cleared focus.
    assert!(scope.set_descendants_focusable("panel", false));
    assert!(!scope.can_request_focus("field"));
    assert!(scope.can_request_focus("panel"));
    assert!(!scope.traversal_ids().contains(&"field"));
    assert_eq!(
        scope.focused_id(),
        Some("panel"),
        "focused descendant was unfocused onto its enclosing scope"
    );
    assert!(scope.set_descendants_focusable("panel", true));

    // descendantsAreTraversable=false only removes descendants from Tab
    // traversal; they can still be focused programmatically.
    assert!(scope.set_descendants_traversable("panel", false));
    assert!(!scope.traversal_ids().contains(&"field"));
    assert!(scope.can_request_focus("field"));
    assert!(!scope.descendants_are_traversable("panel"));
    assert!(scope.set_descendants_traversable("panel", true));

    // PreviouslyFocusedChild restores the history entry, View clears it.
    // Re-focus `field` first: the setter above unfocused it (see the
    // descendantsAreFocusable block), so it must re-enter history via
    // focusing `other` afterwards.
    assert!(scope.focus("field"));
    assert!(scope.focus("other"));
    let _ = scope.unfocus(UnfocusDisposition::PreviouslyFocusedChild);
    assert_eq!(scope.focused_id(), Some("field"));
    let _ = scope.unfocus(UnfocusDisposition::View);
    assert_eq!(scope.focused_id(), None);
    assert!(scope.history.is_empty());
    assert!(scope.focus("panel"));
    let _ = scope.unfocus(UnfocusDisposition::Scope);
    assert_eq!(scope.focused_id(), None);
}

#[test]
fn focus_tree_links_follow_childof_reparenting() {
    // WP-10/FOK-04: scope-parent links are derived from the live
    // `ChildOf` chain of bound surfaces every frame
    // (`sync_focus_tree_links_system`), so ECS reparenting repairs
    // them automatically instead of leaving stale spawn-time links.
    let mut app = gesture_test_app();
    let (form, panel, field, other) = {
        let mut commands = app.world_mut().commands();
        let form = FocusSurface::new("form").spawn_into(&mut commands, None);
        let panel = FocusSurface::new("panel").spawn_into(&mut commands, Some(form));
        let field = FocusSurface::new("field").spawn_into(&mut commands, Some(panel));
        let other = FocusSurface::new("other").spawn_into(&mut commands, None);
        app.world_mut().flush();
        (form, panel, field, other)
    };
    app.update();
    {
        let scope = app.world().resource::<FocusScopeState>();
        assert_eq!(scope.parent_of("field"), Some("panel"));
        assert_eq!(scope.parent_of("panel"), Some("form"));
        assert_eq!(scope.parent_of("form"), None);
    }

    // Reparent `field` under the `other` surface: the link follows.
    {
        let mut commands = app.world_mut().commands();
        commands.entity(field).insert(ChildOf(other));
    }
    app.world_mut().flush();
    app.update();
    assert_eq!(
        app.world().resource::<FocusScopeState>().parent_of("field"),
        Some("other"),
        "reparenting repaired the scope-parent link"
    );

    // Reparent under a plain (non-surface) root: no enclosing surface
    // remains, so the stale link drops entirely.
    let plain_root = {
        let mut commands = app.world_mut().commands();
        let entity = commands.spawn(bevy::ui::Node::default()).id();
        commands.entity(field).insert(ChildOf(entity));
        app.world_mut().flush();
        entity
    };
    let _ = (form, panel, plain_root);
    app.update();
    assert_eq!(
        app.world().resource::<FocusScopeState>().parent_of("field"),
        None,
        "stale link dropped after reparenting out of every surface"
    );
}

#[test]
fn focus_scope_honors_direct_pub_field_mutation() {
    // The `Vec` fields are public API and callers may mutate them directly;
    // later calls must observe those mutations (there is no cached index to
    // go stale), and ancestor walks must still terminate on cyclic links.
    let mut scope = FocusScopeState::new();
    scope.register("a");
    scope.register("b");
    scope.order.push("c".to_string());
    scope.skipped.push("a".to_string());
    assert!(!scope.is_traversable("a"));
    assert_eq!(scope.traversal_ids(), vec!["b", "c"]);
    assert!(scope.focus("c"));

    scope.set_order(&["c", "b"]);
    assert_eq!(scope.order, vec!["c", "b", "a"]);

    // Removing the focused ID directly leaves no stale focused index.
    scope.order.retain(|id| id != "c");
    assert_eq!(scope.focused_index(), None);
    assert!(!scope.can_request_focus("c"));

    // PreviouslyFocusedChild still resolves against the (mutated) order.
    assert!(scope.focus("a"));
    assert!(scope.focus("b"));
    let _ = scope.unfocus(UnfocusDisposition::PreviouslyFocusedChild);
    assert_eq!(scope.focused_id(), Some("a"));

    // A self-referential parent link terminates, and the flagged-ancestor
    // walk agrees with `ancestors` (the node is its own ancestor here).
    scope.parents.push(("a".to_string(), "a".to_string()));
    assert_eq!(scope.ancestors("a"), vec!["a"]);
    assert!(scope.descendants_are_focusable("a"));
    assert!(scope.set_descendants_focusable("a", false));
    assert!(!scope.can_request_focus("a"));
    assert!(scope.is_traversable("b"));
}

#[test]
fn shortcuts_dispatch_intents_to_actions_overrides_and_listeners() {
    let mut app = gesture_test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let actions = counter();
    let overrides = counter();
    let listeners = counter();
    let surface = {
        let mut commands = app.world_mut().commands();
        let actions_counter = Arc::clone(&actions);
        let overrides_counter = Arc::clone(&overrides);
        let listeners_counter = Arc::clone(&listeners);
        let entity = Shortcuts::new()
            .bind(KeyChord::new(KeyCode::KeyS).control(), "save")
            .action("save", move |_, _| bump(&actions_counter))
            .override_action("save", move |_, _| bump(&overrides_counter))
            .listen("save", move |_, _| bump(&listeners_counter))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    assert!(app.world().entity(surface).contains::<ShortcutMap>());
    // WP-10/FOK-03: dispatch originates from the focused entity only
    // (no global fallback), so the surface itself takes focus.
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(surface, FocusCause::Navigated);

    // A plain S does not match Ctrl+S.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyS);
    app.update();
    assert_eq!(count(&actions), 0);
    assert_eq!(count(&overrides), 0);
    {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(KeyCode::KeyS);
        keyboard.clear_just_pressed(KeyCode::KeyS);
    }

    // Ctrl+S resolves the dispatcher override first, then notifies listeners.
    {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.press(KeyCode::ControlLeft);
        keyboard.press(KeyCode::KeyS);
    }
    app.update();
    assert_eq!(count(&actions), 0);
    assert_eq!(count(&overrides), 1);
    assert_eq!(count(&listeners), 1);
    {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(KeyCode::ControlLeft);
        keyboard.release(KeyCode::KeyS);
        keyboard.clear_just_pressed(KeyCode::KeyS);
    }

    // Without an override the action itself runs, and a disabled map stops
    // dispatch entirely.
    app.world_mut()
        .entity_mut(surface)
        .get_mut::<ActionDispatcher>()
        .unwrap()
        .overrides
        .clear();
    {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.press(KeyCode::ControlLeft);
        keyboard.press(KeyCode::KeyS);
    }
    app.update();
    assert_eq!(count(&actions), 1);
    assert_eq!(count(&listeners), 2);
    {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(KeyCode::ControlLeft);
        keyboard.release(KeyCode::KeyS);
        keyboard.clear_just_pressed(KeyCode::KeyS);
    }

    app.world_mut()
        .entity_mut(surface)
        .get_mut::<Actions>()
        .unwrap()
        .enabled = false;
    {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.press(KeyCode::ControlLeft);
        keyboard.press(KeyCode::KeyS);
    }
    app.update();
    assert_eq!(count(&actions), 1, "disabled actions do not dispatch");
    assert_eq!(count(&listeners), 2);
}

/// Bug 3 regression (`FocusSurfaceState` runtime mutation): changing
/// the bound ID after spawn must move the scope registration and the
/// entity map to the new ID (and apply the mutated flags), without
/// re-firing autofocus. On the old code the sync only listened to
/// `Added<FocusSurfaceState>`, so the scope/map kept the stale ID
/// forever and the new ID never registered.
#[test]
fn focus_surface_id_mutation_reregisters_without_refiring_autofocus() {
    let mut app = gesture_test_app();
    let surface = {
        let mut commands = app.world_mut().commands();
        let entity = FocusSurface::new("old")
            .autofocus(true)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    let _other = {
        let mut commands = app.world_mut().commands();
        let entity = FocusSurface::new("other").spawn_into(&mut commands, None);
        app.world_mut().flush();
        entity
    };
    app.update();
    {
        let scope = app.world().resource::<FocusScopeState>();
        assert!(scope.is_registered("old"));
        assert_eq!(
            scope.focused_id(),
            Some("old"),
            "autofocus fired once at spawn"
        );
    }

    // Clear focus everywhere: a changed-pass that (re)ran the
    // autofocus pass would now grab focus for the mutated surface.
    let _ = app
        .world_mut()
        .resource_mut::<FocusScopeState>()
        .unfocus(UnfocusDisposition::Scope);
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert_eq!(app.world().resource::<FocusScopeState>().focused_id(), None);

    // Runtime mutation of the bound state (the public fields are the
    // documented editing surface).
    {
        let mut state = app
            .world_mut()
            .get_mut::<bevy_ui_foundation::input::FocusSurfaceState>(surface)
            .unwrap();
        state.id = "new".to_owned();
        state.can_request_focus = false;
    }
    app.update();
    app.update();

    let scope = app.world().resource::<FocusScopeState>();
    assert!(
        !scope.is_registered("old"),
        "old ID unregistered on mutation"
    );
    assert!(scope.is_registered("new"), "new ID registered on mutation");
    assert!(
        !scope.can_request_focus("new"),
        "mutated canRequestFocus flag applied"
    );
    assert_eq!(
        scope.focused_id(),
        None,
        "autofocus must not refire for a Changed-only pass"
    );
    let _ = scope;
    let map = app
        .world()
        .resource::<bevy_ui_foundation::input::FocusEntityMap>();
    assert_eq!(map.entity_of("new"), Some(surface));
    assert_eq!(map.entity_of("old"), None);
    let _ = map;
    let focus_id = app
        .world()
        .get::<bevy_ui_foundation::input::FocusId>(surface)
        .unwrap();
    assert_eq!(focus_id.0, "new", "FocusId mirror follows the mutated ID");
    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        None,
        "no autofocus refire onto InputFocus either"
    );
}

/// WP-23-3/FOK-03 (polling half): traversal is the terminal intent
/// step. A `Tab` a `FocusKeyHandler` handles must not also step
/// focus — pre-WP-23-3 the polling traversal ran *before* the
/// handler pass, so the handled press traversed anyway (the guard
/// was dispatch-only because the frame marks were not fresh yet).
#[test]
fn handled_tab_does_not_traverse_on_polling_path() {
    let mut app = test_app();
    app.insert_resource(ButtonInput::<KeyCode>::default());

    let handler_calls = counter();
    let handler_counter = Arc::clone(&handler_calls);
    let handler_result: Arc<Mutex<KeyEventResult>> = Arc::new(Mutex::new(KeyEventResult::Handled));
    let result_sink = Arc::clone(&handler_result);

    let mut commands = app.world_mut().commands();
    let first = FocusSurface::new("first-field").spawn_into(&mut commands, None);
    commands
        .entity(first)
        .insert(FocusKeyHandler::new(move |_, event| {
            if event.key_code == KeyCode::Tab {
                bump(&handler_counter);
                *result_sink.lock().unwrap()
            } else {
                KeyEventResult::Ignored
            }
        }));
    let _second = FocusSurface::new("second-field").spawn_into(&mut commands, None);
    app.world_mut().flush();
    app.update();
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(first, FocusCause::Navigated);
    app.update();
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("first-field")
    );

    // Handled Tab: the handler runs, focus does not move.
    press_tab(&mut app, false);
    app.update();
    assert_eq!(count(&handler_calls), 1, "the handler saw the Tab press");
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("first-field"),
        "a handled Tab never reaches the traversal step"
    );
    release_tab(&mut app);

    // Ignored Tab: the handler runs again and traversal steps.
    *handler_result.lock().unwrap() = KeyEventResult::Ignored;
    press_tab(&mut app, false);
    app.update();
    assert_eq!(count(&handler_calls), 2);
    assert_eq!(
        app.world().resource::<FocusScopeState>().focused_id(),
        Some("second-field"),
        "an ignored Tab traverses to the next stop"
    );
    release_tab(&mut app);
}
