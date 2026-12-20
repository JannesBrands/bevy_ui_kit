//! Assistive-technology text actions on real MD3 fields (found-text
//! WP-9/T28): `SetTextSelection`, `ReplaceSelectedText`, and textual
//! `SetValue` requests land on `Md3TextFieldState`/`Md3SearchState`
//! through the production `Update` systems, emit `Md3TextChanged`,
//! and the nodes publish per-grapheme `character_lengths`.
//!
//! Flutter sources: `onSetSelection`/`onSetText` wiring and handlers
//! (`rendering/editable.dart:1380-1386,1403-1411,1533-1535`), the
//! read-only + obscured selection gate (`editable_text.dart:960,2164`,
//! via the WP-3/T24 policy).

use super::common::{
    field_state, observe_text_changed, search_state, settle, spawn_ui, test_app_with_a11y,
};

use accesskit::{Action, ActionData, Invalid, NodeId, TextPosition, TextSelection, TreeId};
use bevy::a11y::{AccessibilityNode, ActionRequest};
use bevy::app::App;
use bevy::ecs::entity::Entity;
use bevy_ui_foundation::{AnnounceOverride, AutovalidateMode, MediaQueryData};

use bevy_ui_material::components::text_inputs::{
    Md3Search, Md3TextField, Md3TextFieldState, Md3TextFormField,
};

/// Required-value validator for the form announce test.
fn required_validator(value: &str) -> Option<String> {
    value.is_empty().then(|| "Required".to_owned())
}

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
        .expect("ActionRequest store registered by the bundle");
    app.update();
    app.update();
}

fn node_selection(app: &App, entity: Entity) -> (usize, usize) {
    let node = app
        .world()
        .get::<AccessibilityNode>(entity)
        .expect("field accessibility node");
    let selection = node.text_selection().expect("published selection");
    (
        selection.anchor.character_index,
        selection.focus.character_index,
    )
}

/// WP-9/T28: `SetTextSelection` sets anchor/caret (byte-offset pub
/// fields stay snapped), `ReplaceSelectedText` replaces through the
/// insert pipeline and emits `Md3TextChanged`, and the node
/// publishes `character_lengths` + the grapheme selection.
#[test]
fn md3_set_selection_replace_and_node_geometry() {
    let mut app = test_app_with_a11y();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello world")
            .spawn(parent, theme)
    });
    settle(&mut app);
    app.update();
    app.update();

    let node = app
        .world()
        .get::<AccessibilityNode>(field)
        .expect("field accessibility node");
    assert_eq!(node.character_lengths(), &[1; 11]);
    assert!(node.supports_action(Action::SetTextSelection));
    assert!(node.supports_action(Action::ReplaceSelectedText));
    assert_eq!(node_selection(&app, field), (11, 11));

    let changed = observe_text_changed(&mut app, field);

    send(&mut app, selection_request(field, 0, 3));
    let state = field_state(&app, field);
    assert_eq!(state.selection, Some((0, 3)));
    assert_eq!(state.cursor, 3);
    assert_eq!(state.selected_text(), Some("hel"));
    assert_eq!(node_selection(&app, field), (0, 3));

    send(
        &mut app,
        text_request(field, Action::ReplaceSelectedText, "bye"),
    );
    let state = field_state(&app, field);
    // "hel" replaced by "bye", the remainder rides along.
    assert_eq!(state.value, "byelo world");
    assert_eq!(state.cursor, 3);
    assert_eq!(state.selection, None);
    assert_eq!(*changed.lock().expect("change log"), ["byelo world"]);
}

/// WP-9/T28: a backward selection keeps its direction (anchor past
/// the caret), an empty replacement deletes only the selection,
/// and a second empty replacement with a collapsed caret is a no-op.
#[test]
fn md3_backward_selection_and_empty_replace_deletes_only() {
    let mut app = test_app_with_a11y();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let changed = observe_text_changed(&mut app, field);

    send(&mut app, selection_request(field, 4, 1));
    let state = field_state(&app, field);
    assert_eq!(state.selection, Some((1, 4)));
    assert_eq!(state.cursor, 1);
    assert_eq!(state.selected_text(), Some("ell"));
    assert_eq!(node_selection(&app, field), (4, 1));

    send(
        &mut app,
        text_request(field, Action::ReplaceSelectedText, ""),
    );
    let state = field_state(&app, field);
    assert_eq!(state.value, "ho");
    assert_eq!(state.cursor, 1);
    assert_eq!(*changed.lock().expect("change log"), ["ho"]);

    // Collapsed caret: empty replacement must not backspace.
    send(
        &mut app,
        text_request(field, Action::ReplaceSelectedText, ""),
    );
    assert_eq!(field_state(&app, field).value, "ho");
    assert_eq!(changed.lock().expect("change log").len(), 1);
}

/// WP-9/T28: textual `SetValue` (`onSetText`) replaces the whole
/// value with the caret at the end; identical replacements emit no
/// event; read-only refuses edits but keeps selection; read-only +
/// obscured refuses selection setting entirely (WP-3/T24).
#[test]
fn md3_set_value_and_policy_gates() {
    let mut app = test_app_with_a11y();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello world")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let changed = observe_text_changed(&mut app, field);

    send(&mut app, selection_request(field, 2, 4));
    send(&mut app, text_request(field, Action::SetValue, "bye"));
    let state = field_state(&app, field);
    assert_eq!(state.value, "bye");
    assert_eq!(state.cursor, 3);
    assert_eq!(state.selection, None);
    assert_eq!(*changed.lock().expect("change log"), ["bye"]);

    send(&mut app, text_request(field, Action::SetValue, "bye"));
    assert_eq!(field_state(&app, field).cursor, 3);
    assert_eq!(
        changed.lock().expect("change log").len(),
        1,
        "identical SetValue emits no change"
    );

    // Read-only (unmasked): edits refused, selection still sets.
    let locked = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("keep")
            .read_only(true)
            .spawn(parent, theme)
    });
    settle(&mut app);
    send(&mut app, selection_request(locked, 0, 2));
    assert_eq!(field_state(&app, locked).cursor, 2);
    send(
        &mut app,
        text_request(locked, Action::ReplaceSelectedText, "drop"),
    );
    send(&mut app, text_request(locked, Action::SetValue, "drop"));
    assert_eq!(
        field_state(&app, locked).value,
        "keep",
        "read-only edits refused on both text actions"
    );

    // Read-only + obscured: interactive selection refused entirely.
    let vault = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("secret")
            .read_only(true)
            .obscure_text(true)
            .spawn(parent, theme)
    });
    settle(&mut app);
    let node = app
        .world()
        .get::<AccessibilityNode>(vault)
        .expect("vault node");
    assert_eq!(
        node.value(),
        Some("\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}"),
        "obscured node publishes bullets only"
    );
    assert_eq!(node.character_lengths(), &[3; 6]);
    send(&mut app, selection_request(vault, 0, 3));
    let state = field_state(&app, vault);
    assert_eq!(state.cursor, 6, "caret stays at the end: selection refused");
    assert_eq!(state.selection, None);
}

/// WP-9/T28: malformed payloads and foreign-node positions are
/// dropped; a bare entity without an MD3 state ignores requests.
#[test]
fn md3_malformed_payloads_are_dropped() {
    let mut app = test_app_with_a11y();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name")
            .value("hello")
            .spawn(parent, theme)
    });
    settle(&mut app);
    let changed = observe_text_changed(&mut app, field);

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

    let numeric = ActionRequest(accesskit::ActionRequest {
        action: Action::SetValue,
        target_tree: TreeId::ROOT,
        target_node: NodeId(field.to_bits()),
        data: Some(ActionData::NumericValue(42.0)),
    });
    send(&mut app, numeric);

    let missing = ActionRequest(accesskit::ActionRequest {
        action: Action::ReplaceSelectedText,
        target_tree: TreeId::ROOT,
        target_node: NodeId(field.to_bits()),
        data: None,
    });
    send(&mut app, missing);

    let bare = app.world_mut().spawn_empty().id();
    send(&mut app, selection_request(bare, 0, 1));
    send(
        &mut app,
        text_request(bare, Action::ReplaceSelectedText, "x"),
    );

    let state = field_state(&app, field);
    assert_eq!(state.value, "hello");
    assert_eq!(state.cursor, 5);
    assert_eq!(state.selection, None);
    assert!(changed.lock().expect("change log").is_empty());
}

/// WP-9/T28: the search bar's query is an editable text too —
/// selection, replacement, and node geometry ride the same handler.
#[test]
fn md3_search_bar_text_actions() {
    let mut app = test_app_with_a11y();
    let search = spawn_ui(&mut app, |parent, theme| {
        Md3Search::new()
            .placeholder("Search")
            .query("hello")
            .spawn(parent, theme)
    });
    settle(&mut app);
    app.update();
    app.update();

    let node = app
        .world()
        .get::<AccessibilityNode>(search)
        .expect("search accessibility node");
    assert_eq!(node.character_lengths(), &[1; 5]);

    let changed = observe_text_changed(&mut app, search);
    send(&mut app, selection_request(search, 0, 2));
    let state = search_state(&app, search);
    assert_eq!(state.selection, Some((0, 2)));
    assert_eq!(state.cursor, 2);

    send(
        &mut app,
        text_request(search, Action::ReplaceSelectedText, "bye"),
    );
    let state = search_state(&app, search);
    assert_eq!(state.query, "byello");
    assert_eq!(state.cursor, 3);
    assert_eq!(*changed.lock().expect("change log"), ["byello"]);
    assert_eq!(node_selection(&app, search), (3, 3));
}

/// WP-26-3/TXT-09: `invalid` publishes at runtime (and clears
/// again), not only from the spawn snapshot — the interaction
/// error flag the projection reads stays live in the visual sync
/// (Flutter `wrapWithSemantics`, `form.dart:844,874`).
#[test]
fn md3_runtime_validation_publishes_invalid() {
    let mut app = test_app_with_a11y();
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextField::new("Name").value("x").spawn(parent, theme)
    });
    settle(&mut app);
    app.update();
    app.update();
    fn invalid_of(app: &App, entity: Entity) -> Option<Invalid> {
        app.world()
            .entity(entity)
            .get::<AccessibilityNode>()
            .and_then(|node| node.invalid())
    }
    assert_eq!(invalid_of(&app, field), None, "valid at spawn");

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .error_text = "Required".to_owned();
    settle(&mut app);
    app.update();
    app.update();
    assert_eq!(
        invalid_of(&app, field),
        Some(Invalid::True),
        "runtime error publishes invalid"
    );

    app.world_mut()
        .get_mut::<Md3TextFieldState>(field)
        .expect("state")
        .error_text = String::new();
    settle(&mut app);
    app.update();
    app.update();
    assert_eq!(
        invalid_of(&app, field),
        None,
        "cleared error clears invalid"
    );
}

/// WP-26-3/TXT-09: the form sync announces a newly appearing
/// validation error assertively (Flutter `validate()` announcing
/// the first error, `form.dart:405-431`).
#[test]
fn md3_form_validation_announces_error() {
    let mut app = test_app_with_a11y();
    app.insert_resource(MediaQueryData::default().with_supports_announce(true));
    let field = spawn_ui(&mut app, |parent, theme| {
        Md3TextFormField::new("Email")
            .validator(required_validator)
            .autovalidate(AutovalidateMode::Always)
            .spawn(parent, theme)
    });
    settle(&mut app);
    app.update();

    assert_eq!(field_state(&app, field).error_text, "Required");
    let announcement = app
        .world()
        .entity(field)
        .get::<AnnounceOverride>()
        .expect("validation error announces");
    assert_eq!(announcement.message, "Required");
    assert_eq!(announcement.live, accesskit::Live::Assertive);
}
