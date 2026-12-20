//! Accessibility action-request tests: `Click` must fire `Activate`
//! observers, `Focus` must move input focus, and requests for dead
//! entities must be dropped without panicking.

// Integration tests assert on spawned ECS state: unwraps/expects here
// are test failures, not production panics.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

use std::time::Duration;

use accesskit::{Action, ActionData, NodeId, TextPosition, TextSelection, TreeId};
use bevy::a11y::{AccessibilityNode, ActionRequest};
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::ResMut;
use bevy::input_focus::InputFocus;
use bevy::time::TimeUpdateStrategy;
use bevy::ui_widgets::Activate;
use bevy_ui_foundation::{FormFieldState, SemanticsProperties, UiText};

use common::{spawn_root, test_app};

/// Counts `Activate` observer invocations.
#[derive(Resource, Default)]
struct ActivateCount(u32);

const fn action_request(entity: Entity, action: Action) -> ActionRequest {
    ActionRequest(accesskit::ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: NodeId(entity.to_bits()),
        data: None,
    })
}

fn count_activations(app: &bevy::app::App) -> u32 {
    app.world().resource::<ActivateCount>().0
}

#[test]
fn click_action_request_triggers_activate_observer() {
    let mut app = test_app();
    app.init_resource::<ActivateCount>();
    app.add_observer(
        |_activate: On<Activate>, mut count: ResMut<ActivateCount>| {
            count.0 += 1;
        },
    );
    let entity = app.world_mut().spawn_empty().id();
    app.world_mut()
        .write_message(action_request(entity, Action::Click));
    app.update();

    assert_eq!(count_activations(&app), 1);
}

#[test]
fn focus_action_request_sets_input_focus() {
    let mut app = test_app();
    let entity = app.world_mut().spawn_empty().id();
    let other = app.world_mut().spawn_empty().id();

    app.world_mut()
        .write_message(action_request(entity, Action::Focus));
    app.update();

    assert_eq!(
        app.world().resource::<InputFocus>().get(),
        Some(entity),
        "Focus must move input focus to the target (not {other:?})"
    );
}

#[test]
fn action_request_for_despawned_entity_is_dropped_without_panic() {
    let mut app = test_app();
    app.init_resource::<ActivateCount>();
    app.add_observer(
        |_activate: On<Activate>, mut count: ResMut<ActivateCount>| {
            count.0 += 1;
        },
    );

    let dead = app.world_mut().spawn_empty().id();
    app.world_mut().entity_mut(dead).despawn();

    // Both actions target a despawned entity: no panic, no observer,
    // no focus change.
    app.world_mut()
        .write_message(action_request(dead, Action::Click));
    app.world_mut()
        .write_message(action_request(dead, Action::Focus));
    app.update();

    assert_eq!(count_activations(&app), 0);
    assert_eq!(app.world().resource::<InputFocus>().get(), None);
}

#[test]
fn unsupported_action_request_is_ignored() {
    let mut app = test_app();
    app.init_resource::<ActivateCount>();
    app.add_observer(
        |_activate: On<Activate>, mut count: ResMut<ActivateCount>| {
            count.0 += 1;
        },
    );

    let entity = app.world_mut().spawn_empty().id();
    app.world_mut()
        .write_message(action_request(entity, Action::Blur));
    app.world_mut()
        .write_message(action_request(entity, Action::ShowContextMenu));
    app.update();

    assert_eq!(count_activations(&app), 0);
    assert_eq!(app.world().resource::<InputFocus>().get(), None);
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

/// Builds a `ReplaceSelectedText` request carrying `text`.
fn replace_request(entity: Entity, text: &str) -> ActionRequest {
    ActionRequest(accesskit::ActionRequest {
        action: Action::ReplaceSelectedText,
        target_tree: TreeId::ROOT,
        target_node: NodeId(entity.to_bits()),
        data: Some(ActionData::Value(Box::from(text))),
    })
}

#[test]
fn set_text_selection_sets_anchor_and_cursor_clamped_to_the_value() {
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(FormFieldState::new("f", "").with_value("hello world"))
        .id();

    app.world_mut()
        .write_message(selection_request(entity, 0, 3));
    app.update();
    let field = app.world().get::<FormFieldState>(entity).expect("field");
    assert_eq!(field.selection_anchor, Some(0));
    assert_eq!(field.cursor_char, 3);
    assert_eq!(field.selected_text(), Some("hel"));

    // Out-of-range indices clamp to the grapheme length.
    app.world_mut()
        .write_message(selection_request(entity, 5, 99));
    app.update();
    let field = app.world().get::<FormFieldState>(entity).expect("field");
    assert_eq!(field.selection_anchor, Some(5));
    assert_eq!(field.cursor_char, 11);
    assert_eq!(field.selected_text(), Some(" world"));
}

#[test]
fn set_text_selection_with_foreign_node_or_no_field_is_dropped() {
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(FormFieldState::new("f", "").with_value("hello"))
        .id();
    let foreign = NodeId(999_999);
    let mut request = selection_request(entity, 0, 2);
    request.0.data = Some(ActionData::SetTextSelection(TextSelection {
        anchor: TextPosition {
            node: foreign,
            character_index: 0,
        },
        focus: TextPosition {
            node: foreign,
            character_index: 2,
        },
    }));
    app.world_mut().write_message(request);

    // A target without a FormFieldState drops the action silently.
    let bare = app.world_mut().spawn_empty().id();
    app.world_mut().write_message(selection_request(bare, 0, 1));
    app.update();

    let field = app.world().get::<FormFieldState>(entity).expect("field");
    assert_eq!(field.selection_anchor, None);
    assert_eq!(field.cursor_char, 5, "caret stays at the with_value end");
}

#[test]
fn replace_selected_text_replaces_selection_and_respects_read_only() {
    let mut app = test_app();
    let entity = app
        .world_mut()
        .spawn(FormFieldState::new("f", "").with_value("hello"))
        .id();
    app.world_mut()
        .get_mut::<FormFieldState>(entity)
        .expect("field")
        .select_all();

    app.world_mut()
        .write_message(replace_request(entity, "bye"));
    app.update();
    let field = app.world().get::<FormFieldState>(entity).expect("field");
    assert_eq!(field.value, "bye");
    assert_eq!(field.cursor_char, 3);
    assert_eq!(field.selection_anchor, None);

    // Read-only: replacement is refused, selection setting still works.
    let locked = app
        .world_mut()
        .spawn(
            FormFieldState::new("g", "")
                .read_only(true)
                .with_value("keep"),
        )
        .id();
    app.world_mut()
        .write_message(replace_request(locked, "drop"));
    app.world_mut()
        .write_message(selection_request(locked, 0, 2));
    app.update();
    let field = app.world().get::<FormFieldState>(locked).expect("field");
    assert_eq!(field.value, "keep", "read-only replacement refused");
    assert_eq!(field.cursor_char, 2, "selection movement still applies");

    // An empty replacement with no selection changes nothing.
    app.world_mut().write_message(replace_request(entity, ""));
    app.update();
    let field = app.world().get::<FormFieldState>(entity).expect("field");
    assert_eq!(field.value, "bye", "no selection to delete: unchanged");
}

/// WP-28-1/TXT-07: `ReplaceSelectedText` feeds the host clock into
/// the timed insert path, so a collapsed AT insert joins the same
/// anchored 500 ms undo throttle as keyboard edits: edits at 0, 300
/// and 600 ms form two undo groups (the 600 ms edit is > 500 ms past
/// the group anchor 0, Flutter `_throttle`,
/// `widgets/undo_history.dart:502-521`).
#[test]
fn replace_selected_text_uses_host_clock_for_the_anchored_undo_throttle() {
    let mut app = test_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.world_mut()
        .resource_mut::<bevy::time::Time<bevy::time::Virtual>>()
        .set_max_delta(Duration::from_secs(60));
    app.update();
    let entity = app.world_mut().spawn(FormFieldState::new("f", "")).id();

    app.world_mut().write_message(replace_request(entity, "a"));
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        300,
    )));
    app.world_mut().write_message(replace_request(entity, "b"));
    app.update();
    app.world_mut().write_message(replace_request(entity, "c"));
    app.update();
    let field = app.world().get::<FormFieldState>(entity).expect("field");
    assert_eq!(field.value, "abc");

    let mut field = app
        .world_mut()
        .get_mut::<FormFieldState>(entity)
        .expect("field");
    assert!(field.undo());
    assert_eq!(
        field.value, "ab",
        "the 600 ms edit formed a new group after the anchored window"
    );
    assert!(field.undo());
    assert_eq!(field.value, "", "the first group covers 0..300 ms");
}

/// WP-9/T28 + WP-3/T24: `SetTextSelection` is refused on a
/// read-only masked field (interactive selection disabled,
/// Flutter `editable_text.dart:960,2164`), while a masked editable
/// field still accepts it (password selection review).
#[test]
fn set_text_selection_respects_read_only_masked_policy() {
    let mut app = test_app();

    let vault = app
        .world_mut()
        .spawn(FormFieldState::new("vault", "").with_value("secret"))
        .id();
    {
        let mut field = app
            .world_mut()
            .get_mut::<FormFieldState>(vault)
            .expect("field");
        field.masked = true;
        field.read_only = true;
    }
    app.world_mut()
        .write_message(selection_request(vault, 0, 3));
    app.update();
    let field = app.world().get::<FormFieldState>(vault).expect("field");
    assert_eq!(field.selection_anchor, None, "selection refused");
    assert_eq!(field.cursor_char, 6, "caret stays at the with_value end");

    let masked = app
        .world_mut()
        .spawn(FormFieldState::new("pass", "").with_value("hunter2"))
        .id();
    app.world_mut()
        .get_mut::<FormFieldState>(masked)
        .expect("field")
        .masked = true;
    app.world_mut()
        .write_message(selection_request(masked, 0, 3));
    app.update();
    let field = app.world().get::<FormFieldState>(masked).expect("field");
    assert_eq!(field.selection_anchor, Some(0));
    assert_eq!(field.cursor_char, 3);
}

#[test]
fn ui_text_semantics_label_attaches_a_labelled_a11y_node() {
    let mut app = test_app();
    let labelled = spawn_root(&mut app, UiText::new("Save").semantics_label("Save button"));
    let node = app
        .world()
        .get::<AccessibilityNode>(labelled)
        .expect("labelled node");
    assert_eq!(node.0.label(), Some("Save button"));
    assert_eq!(
        app.world()
            .get::<SemanticsProperties>(labelled)
            .expect("properties")
            .label
            .as_deref(),
        Some("Save button")
    );

    let plain = spawn_root(&mut app, UiText::new("Plain"));
    assert!(
        app.world().get::<AccessibilityNode>(plain).is_none(),
        "no label, no a11y node"
    );
}
