//! Accessibility wiring for the `CupertinoPlugin` bundle: Bevy's
//! `AccessibilityPlugin` is registered (guarded) by the bundle, and the
//! foundation action-request handler (registered by
//! `UiFoundationPlugin`, which the bundle pulls in) turns an AccessKit
//! `Click` action request for a Cupertino button into an `Activate`
//! event on the button entity, and a `Focus` request into input focus.
//!
//! The shared harness otherwise builds apps from the group plugins only,
//! so this binary deliberately constructs its app from the full bundle.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::float_cmp_const
)]

use std::time::Duration;

use accesskit::{Action, ActionData, NodeId, TextPosition, TextSelection, TreeId};
use bevy::MinimalPlugins;
use bevy::a11y::{AccessibilityRequested, ActionRequest, ManageAccessibilityUpdates};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::input_focus::InputFocus;
use bevy::prelude::Node;
use bevy::time::TimeUpdateStrategy;
use bevy::ui_widgets::Activate;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;
use bevy_ui_cupertino::{
    CupertinoButton, CupertinoPlugin, CupertinoTextChanged, CupertinoTextField,
    CupertinoTextFieldState,
};

/// Counts `Activate` observer invocations.
#[derive(Resource, Default)]
struct ActivateCount(u32);

/// Records every `CupertinoTextChanged` value in firing order.
#[derive(Resource, Default)]
struct ChangedTexts(Vec<String>);

fn observe_text_changed(app: &mut App) {
    app.init_resource::<ChangedTexts>();
    app.add_observer(
        |event: On<CupertinoTextChanged>, mut changed: ResMut<ChangedTexts>| {
            changed.0.push(event.text.clone());
        },
    );
}

fn changed_texts(app: &App) -> Vec<String> {
    app.world()
        .get_resource::<ChangedTexts>()
        .map_or_else(Vec::new, |changed| changed.0.clone())
}

/// Builds the solo-host app: `MinimalPlugins` + `CupertinoPlugin` only.
fn cupertino_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(CupertinoPlugin);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.update();
    app
}

/// Builds an AccessKit action request for `entity` (Bevy's winit
/// accessibility integration derives the node id from the entity bits).
const fn action_request(entity: Entity, action: Action) -> ActionRequest {
    ActionRequest(accesskit::ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: NodeId(entity.to_bits()),
        data: None,
    })
}

#[test]
fn cupertino_plugin_registers_the_accessibility_plugin() {
    let mut app = cupertino_app();
    assert!(
        app.is_plugin_added::<bevy_a11y::AccessibilityPlugin>(),
        "CupertinoPlugin must register Bevy's AccessibilityPlugin"
    );
    assert!(
        app.world().contains_resource::<AccessibilityRequested>(),
        "the accessibility plugin initialises its requested resource"
    );
    assert!(
        app.world()
            .contains_resource::<ManageAccessibilityUpdates>(),
        "the accessibility plugin initialises its managed-updates resource"
    );

    // Guarded registration: a second bundle add keeps exactly one.
    app.add_plugins(CupertinoPlugin);
    assert!(app.is_plugin_added::<bevy_a11y::AccessibilityPlugin>());
}

#[test]
fn click_action_request_activates_a_cupertino_button() {
    let mut app = cupertino_app();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let button = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        CupertinoButton::filled("Save").spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.update();

    // The button carries its labelled button accessibility node.
    let node = app
        .world()
        .get::<bevy_a11y::AccessibilityNode>(button)
        .expect("button accessibility node");
    assert_eq!(node.role(), accesskit::Role::Button);
    assert_eq!(node.label(), Some("Save"));

    app.init_resource::<ActivateCount>();
    app.add_observer(
        |_activate: On<Activate>, mut count: ResMut<ActivateCount>| {
            count.0 += 1;
        },
    );

    app.world_mut()
        .write_message(action_request(button, Action::Click))
        .expect("ActionRequest message store is registered by the bundle");
    app.update();

    assert_eq!(
        app.world().resource::<ActivateCount>().0,
        1,
        "a Click action request fires exactly one Activate on the button"
    );
}

#[test]
fn focus_action_request_focuses_a_cupertino_text_field() {
    let mut app = cupertino_app();
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let field = {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        CupertinoTextField::new()
            .placeholder("Name")
            .spawn(&mut commands, parent, &theme)
    };
    app.world_mut().flush();
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), None);

    app.world_mut()
        .write_message(action_request(field, Action::Focus))
        .expect("ActionRequest message store is registered by the bundle");
    app.update();

    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(field),
        "a Focus action request moves input focus onto the field root"
    );
}

/// Builds a `SetTextSelection` request for `entity` (grapheme indices).
const fn selection_request(entity: Entity, anchor: usize, focus: usize) -> ActionRequest {
    let node = NodeId(entity.to_bits());
    ActionRequest(accesskit::ActionRequest {
        action: Action::SetTextSelection,
        target_tree: TreeId::ROOT,
        target_node: node,
        data: Some(ActionData::SetTextSelection(TextSelection {
            anchor: TextPosition {
                node,
                character_index: anchor,
            },
            focus: TextPosition {
                node,
                character_index: focus,
            },
        })),
    })
}

/// Builds a text-payload request (`ReplaceSelectedText`/`SetValue`).
fn text_request(entity: Entity, action: Action, text: &str) -> ActionRequest {
    ActionRequest(accesskit::ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: NodeId(entity.to_bits()),
        data: Some(ActionData::Value(Box::from(text))),
    })
}

fn send(app: &mut App, request: ActionRequest) {
    app.world_mut()
        .write_message(request)
        .expect("ActionRequest message store is registered by the bundle");
    app.update();
    app.update();
}

fn spawn_field(app: &mut App, field: CupertinoTextField) -> Entity {
    let theme = app.world().resource::<CupertinoThemeData>().clone();
    let mut commands = app.world_mut().commands();
    let parent = commands.spawn(Node::default()).id();
    field.spawn(&mut commands, parent, &theme)
}

fn field_state(app: &App, field: Entity) -> CupertinoTextFieldState {
    app.world()
        .get::<CupertinoTextFieldState>(field)
        .expect("field state")
        .clone()
}

/// WP-9/T28: `SetTextSelection` on a real Cupertino field sets
/// anchor + caret (both directions, out-of-range clamps), and the
/// node publishes the matching grapheme selection. Flutter:
/// `onSetSelection` (`rendering/editable.dart:1381,1533-1535`).
#[test]
fn set_text_selection_applies_to_a_real_cupertino_field() {
    let mut app = cupertino_app();
    let field = spawn_field(&mut app, CupertinoTextField::new().value("hello world"));
    app.world_mut().flush();
    app.update();
    app.update();

    // Node geometry before any selection: lengths + caret at end.
    let node = app
        .world()
        .get::<bevy_a11y::AccessibilityNode>(field)
        .expect("field accessibility node");
    assert_eq!(node.character_lengths(), &[1; 11]);
    assert!(node.supports_action(Action::SetTextSelection));
    assert!(node.supports_action(Action::ReplaceSelectedText));
    let selection = node.text_selection().expect("published selection");
    assert_eq!(selection.anchor.character_index, 11);
    assert_eq!(selection.focus.character_index, 11);

    send(&mut app, selection_request(field, 0, 3));
    let state = field_state(&app, field);
    assert_eq!(state.selection_anchor, Some(0));
    assert_eq!(state.cursor, 3);
    assert_eq!(state.selected_text(), "hel");
    let node = app
        .world()
        .get::<bevy_a11y::AccessibilityNode>(field)
        .expect("field accessibility node");
    let selection = node.text_selection().expect("published selection");
    assert_eq!(selection.anchor.character_index, 0);
    assert_eq!(selection.focus.character_index, 3);

    // Backward selection keeps its direction.
    send(&mut app, selection_request(field, 5, 2));
    let state = field_state(&app, field);
    assert_eq!(state.selection_anchor, Some(5));
    assert_eq!(state.cursor, 2);
    assert_eq!(state.selected_text(), "llo");

    // Out-of-range indices clamp to the grapheme length; the
    // degenerate range normalizes to a collapsed caret at the end.
    send(&mut app, selection_request(field, 90, 99));
    let state = field_state(&app, field);
    assert_eq!(state.cursor, 11);
    assert_eq!(state.selection_anchor, None);
    assert!(!state.has_selection());
}

/// WP-9/T28: `ReplaceSelectedText` replaces the selection through
/// the insert pipeline and emits `CupertinoTextChanged`; an empty
/// payload deletes only the selection; read-only refuses the edit
/// but keeps selection setting. Flutter: `onReplaceSelectedText`-equivalent
/// typing semantics (`rendering/editable.dart:1384-1386` gate).
#[test]
fn replace_selected_text_applies_and_respects_read_only() {
    let mut app = cupertino_app();
    let field = spawn_field(&mut app, CupertinoTextField::new().value("hello"));
    app.world_mut().flush();
    app.update();
    observe_text_changed(&mut app);

    send(&mut app, selection_request(field, 0, 5));
    send(
        &mut app,
        text_request(field, Action::ReplaceSelectedText, "bye"),
    );
    let state = field_state(&app, field);
    assert_eq!(state.value, "bye");
    assert_eq!(state.cursor, 3);
    assert_eq!(state.selection_anchor, None);
    assert_eq!(changed_texts(&app), ["bye"]);

    // Empty payload deletes the selection only.
    send(&mut app, selection_request(field, 0, 3));
    send(
        &mut app,
        text_request(field, Action::ReplaceSelectedText, ""),
    );
    let state = field_state(&app, field);
    assert_eq!(state.value, "");
    assert_eq!(changed_texts(&app), ["bye", ""]);

    // Empty payload with a collapsed caret is a no-op (no backspace).
    let field = spawn_field(
        &mut app,
        CupertinoTextField::new().value("ab").read_only(true),
    );
    app.world_mut().flush();
    app.update();
    send(&mut app, selection_request(field, 1, 1));
    send(
        &mut app,
        text_request(field, Action::ReplaceSelectedText, "x"),
    );
    let state = field_state(&app, field);
    assert_eq!(state.value, "ab", "read-only replacement refused");
    assert_eq!(
        field_state(&app, field).cursor,
        1,
        "selection still applies"
    );
    assert_eq!(
        changed_texts(&app),
        ["bye", ""],
        "no read-only change event"
    );
}

/// WP-28-1/TXT-07: `ReplaceSelectedText` feeds the host clock into
/// the timed insert path, so AT edits share the anchored 500 ms undo
/// throttle: edits at 0, 300 and 600 ms form two groups (Flutter
/// `_throttle`, `widgets/undo_history.dart:502-521`).
#[test]
fn replace_selected_text_uses_host_clock_for_the_anchored_undo_throttle() {
    let mut app = cupertino_app();
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    let field = spawn_field(&mut app, CupertinoTextField::new());
    app.world_mut().flush();
    app.update();

    app.world_mut()
        .write_message(text_request(field, Action::ReplaceSelectedText, "a"))
        .expect("ActionRequest message store");
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        300,
    )));
    app.world_mut()
        .write_message(text_request(field, Action::ReplaceSelectedText, "b"))
        .expect("ActionRequest message store");
    app.update();
    app.world_mut()
        .write_message(text_request(field, Action::ReplaceSelectedText, "c"))
        .expect("ActionRequest message store");
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    assert_eq!(field_state(&app, field).value, "abc");

    let mut state = app
        .world_mut()
        .get_mut::<CupertinoTextFieldState>(field)
        .expect("field state");
    assert!(state.undo(field).is_some());
    assert_eq!(
        state.value, "ab",
        "the 600 ms edit formed a new group after the anchored window"
    );
    assert!(state.undo(field).is_some());
    assert_eq!(state.value, "", "the first group covers 0..300 ms");
}

/// WP-9/T28: textual `SetValue` (`onSetText`) replaces the whole
/// value, collapses the caret at the end, and emits the change
/// event only when the value actually changes. Flutter:
/// `rendering/editable.dart:1384-1386,1403-1411`.
#[test]
fn set_value_replaces_the_whole_cupertino_value() {
    let mut app = cupertino_app();
    let field = spawn_field(&mut app, CupertinoTextField::new().value("hello world"));
    app.world_mut().flush();
    app.update();
    observe_text_changed(&mut app);

    send(&mut app, selection_request(field, 2, 4));
    send(&mut app, text_request(field, Action::SetValue, "bye"));
    let state = field_state(&app, field);
    assert_eq!(state.value, "bye");
    assert_eq!(state.cursor, 3);
    assert_eq!(state.selection_anchor, None);
    assert_eq!(changed_texts(&app), ["bye"]);

    // Identical replacement: no event, caret stays collapsed at end.
    send(&mut app, text_request(field, Action::SetValue, "bye"));
    let state = field_state(&app, field);
    assert_eq!(state.value, "bye");
    assert_eq!(state.cursor, 3);
    assert_eq!(changed_texts(&app), ["bye"]);

    // Empty payload clears the value through the same path.
    send(&mut app, text_request(field, Action::SetValue, ""));
    let state = field_state(&app, field);
    assert_eq!(state.value, "");
    assert_eq!(changed_texts(&app), ["bye", ""]);
}

/// WP-9/T28: malformed payloads, foreign-node positions, and
/// targets without a Cupertino state are dropped silently.
#[test]
fn malformed_text_action_payloads_are_dropped() {
    let mut app = cupertino_app();
    let field = spawn_field(&mut app, CupertinoTextField::new().value("hello"));
    app.world_mut().flush();
    app.update();
    observe_text_changed(&mut app);

    // Foreign node in the selection payload.
    let mut request = selection_request(field, 0, 2);
    request.0.data = Some(ActionData::SetTextSelection(TextSelection {
        anchor: TextPosition {
            node: NodeId(999_999),
            character_index: 0,
        },
        focus: TextPosition {
            node: NodeId(999_999),
            character_index: 2,
        },
    }));
    send(&mut app, request);

    // Missing payload, numeric payload on a text action.
    send(&mut app, action_request(field, Action::ReplaceSelectedText));
    let numeric = ActionRequest(accesskit::ActionRequest {
        action: Action::SetValue,
        target_tree: TreeId::ROOT,
        target_node: NodeId(field.to_bits()),
        data: Some(ActionData::NumericValue(42.0)),
    });
    send(&mut app, numeric);

    // A bare entity carries no Cupertino state.
    let bare = app.world_mut().spawn_empty().id();
    send(&mut app, selection_request(bare, 0, 1));
    send(
        &mut app,
        text_request(bare, Action::ReplaceSelectedText, "x"),
    );

    let state = field_state(&app, field);
    assert_eq!(state.value, "hello");
    assert_eq!(state.cursor, 5, "caret untouched by dropped requests");
    assert_eq!(state.selection_anchor, None);
    assert_eq!(changed_texts(&app), Vec::<String>::new());
}

/// WP-9/T28: `character_lengths` are per-grapheme byte lengths of
/// the published display text — combining clusters count once, and
/// a secure field publishes bullets, never the secret.
#[test]
fn character_lengths_publish_grapheme_geometry_without_leaking() {
    let mut app = cupertino_app();
    let field = spawn_field(&mut app, CupertinoTextField::new().value("e\u{301}x"));
    app.world_mut().flush();
    app.update();
    app.update();
    let node = app
        .world()
        .get::<bevy_a11y::AccessibilityNode>(field)
        .expect("field accessibility node");
    assert_eq!(
        node.character_lengths(),
        &[3, 1],
        "e + combining acute is one 3-byte cluster"
    );

    let secure = spawn_field(
        &mut app,
        CupertinoTextField::new().value("secret").secure(true),
    );
    app.world_mut().flush();
    app.update();
    app.update();
    let node = app
        .world()
        .get::<bevy_a11y::AccessibilityNode>(secure)
        .expect("secure field node");
    assert_eq!(
        node.value(),
        Some("\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}")
    );
    assert_eq!(node.character_lengths(), &[3; 6]);
}
