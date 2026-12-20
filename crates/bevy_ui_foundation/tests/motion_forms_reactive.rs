//! Headless tests for `motion`, `input` (`FormGroupState`, `FocusScopeState`, `OverlayPortal`),
//! and native Bevy ECS reactive bindings (`ReactiveText`, `ReactiveVisible`, `ReactiveProgress`,
//! `KeyedList`).

// Integration tests assert on spawned ECS state: unwraps, expects, and
// assertion failures here are test failures, not production panics.
#![allow(clippy::unwrap_used, clippy::similar_names, clippy::str_to_string)]

use bevy::app::App;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::resource::Resource;
use bevy::ui::{Display, Node, Val, widget::Text};
use bevy_ui_foundation::input::AutovalidateMode;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::reactive::{
    ReactiveBuilder, ReactiveEffect, ReactiveOutput, ValueNotifier,
};
use bevy_ui_foundation::{AnimatedOpacityState, AnimatedVisibilityState};

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Resource, Default, Debug)]
struct DemoCounter {
    count: usize,
    visible: bool,
    progress: f32,
    keys: Vec<u32>,
}

#[derive(Resource, Default, Debug, PartialEq, Eq)]
struct NotifiedCount {
    count: usize,
}

#[path = "common/mod.rs"]
#[allow(dead_code, clippy::redundant_pub_crate)]
mod common;

/// App with the demo reactive resource: [`common::test_app`] plus
/// `DemoCounter` registered as a reactive resource and keyed list.
fn reactive_test_app() -> App {
    let mut app = common::test_app();
    let _ = app
        .init_resource::<DemoCounter>()
        .register_reactive_resource::<DemoCounter>()
        .register_keyed_list::<u32, DemoCounter>();
    app
}

#[test]
fn springs_retarget_smoothly_and_snap_on_reduced_motion() {
    let mut spring = SpringScalar::new(0.0);
    spring.set_target(100.0);
    for _ in 0..6 {
        let _ = spring.step(0.016, false);
    }
    let mid_val = spring.value;
    let mid_vel = spring.velocity;
    assert!(mid_val > 1.0 && mid_val < 100.0);
    assert!(mid_vel > 0.0);

    // Mid-flight retargeting preserves current value & velocity (no jump).
    spring.set_target(20.0);
    assert!((spring.value - mid_val).abs() < 1e-6);
    assert!((spring.velocity - mid_vel).abs() < 1e-6);

    // Reduced motion snaps immediately.
    let _ = spring.step(0.016, true);
    assert!((spring.value - 20.0).abs() < 1e-6);
    assert!(spring.velocity.abs() < 1e-6);
}

#[test]
fn animated_opacity_and_visibility_honor_reduced_motion() {
    let mut app = reactive_test_app();
    app.world_mut()
        .resource_mut::<UiMotionConfig>()
        .reduced_motion = true;

    let (op_entity, vis_entity) = {
        let mut commands = app.world_mut().commands();
        let op = AnimatedOpacity::new_spring(1.0, SpringDescription::new(1.0, 300.0, 32.0))
            .spawn_into(&mut commands, None);
        let vis = AnimatedVisibility::new_spring(true, SpringDescription::new(1.0, 300.0, 32.0))
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        (op, vis)
    };

    app.world_mut()
        .entity_mut(op_entity)
        .get_mut::<AnimatedOpacityState>()
        .unwrap()
        .set_target(0.25);
    app.world_mut()
        .entity_mut(vis_entity)
        .get_mut::<AnimatedVisibilityState>()
        .unwrap()
        .set_visible(false);
    app.update();

    let opacity = app.world().entity(op_entity).get::<UiOpacity>().unwrap().0;
    assert!((opacity - 0.25).abs() < 1e-4);
    let vis_node = app.world().entity(vis_entity).get::<Node>().unwrap();
    assert_eq!(vis_node.display, Display::None);
}

#[test]
fn form_validation_focus_scope_and_overlay_portal() {
    let mut app = reactive_test_app();

    // FocusScope traversal
    {
        let mut scope = app.world_mut().resource_mut::<FocusScopeState>();
        scope.register("email");
        scope.register("password");
        assert!(scope.focus("email"));
        assert_eq!(scope.focus_next(), Some("password"));
        assert_eq!(scope.focus_prev(), Some("email"));
    }

    // FormGroupState UTF-8 editing + validation
    let mut email = FormFieldState::new("email", "Email");
    email.insert_str("café@example.com");
    let mut pass = FormFieldState::new("password", "Password").masked(true);
    pass.insert_str("abc");
    assert_eq!(pass.display_text(), "•••");

    let mut form = FormGroupState::new(vec![email, pass]);
    let ok = form.validate_with(|field| match field.id.as_str() {
        "email" if !field.value.contains('@') => Some("Invalid email".into()),
        "password" if field.char_len() < 6 => Some("At least 6 characters".into()),
        _ => None,
    });
    assert!(!ok);
    assert_eq!(form.first_error(), Some("At least 6 characters"));

    // OverlayPortal open/close syncs Display
    let portal = {
        let mut commands = app.world_mut().commands();
        let p = OverlayPortalBuilder::new()
            .open(false)
            .spawn_into(&mut commands, None);
        app.world_mut().flush();
        p
    };
    app.update();
    assert_eq!(
        app.world().entity(portal).get::<Node>().unwrap().display,
        Display::None
    );

    app.world_mut()
        .entity_mut(portal)
        .get_mut::<OverlayPortal>()
        .unwrap()
        .open = true;
    app.update();
    assert_eq!(
        app.world().entity(portal).get::<Node>().unwrap().display,
        Display::Flex
    );
}

#[test]
fn reactive_leaf_bindings_and_keyed_list_preserve_existing_rows() {
    let mut app = reactive_test_app();
    {
        let mut state = app.world_mut().resource_mut::<DemoCounter>();
        state.count = 1;
        state.visible = false;
        state.progress = 0.25;
        state.keys = vec![10, 20];
    }

    let (text_e, vis_e, prog_e, list_e) = {
        let mut commands = app.world_mut().commands();
        let text_e = commands
            .spawn((
                Text::new(""),
                ReactiveText::<DemoCounter>::new(|s| format!("Count: {}", s.count)),
            ))
            .id();
        let vis_e = commands
            .spawn((
                Node::default(),
                ReactiveVisible::<DemoCounter>::new(|s| s.visible),
            ))
            .id();
        let prog_e = commands
            .spawn((
                Node::default(),
                ReactiveProgress::<DemoCounter>::new(|s| s.progress),
            ))
            .id();
        let list_e = commands
            .spawn((
                Node::default(),
                KeyedList::<u32, DemoCounter>::new(
                    |s| s.keys.clone(),
                    |key, _state, commands, parent| {
                        UiText::new(format!("Row {key}")).spawn_into(commands, Some(parent))
                    },
                ),
            ))
            .id();
        app.world_mut().flush();
        (text_e, vis_e, prog_e, list_e)
    };

    app.update();
    assert_eq!(
        app.world().entity(text_e).get::<Text>().unwrap().0,
        "Count: 1"
    );
    assert_eq!(
        app.world().entity(vis_e).get::<Node>().unwrap().display,
        Display::None
    );
    assert_eq!(
        app.world().entity(prog_e).get::<Node>().unwrap().width,
        Val::Percent(25.0)
    );

    let row_20_before = app
        .world()
        .entity(list_e)
        .get::<KeyedList<u32, DemoCounter>>()
        .unwrap()
        .items[&20];

    // Mutate resource: remove key 10, keep key 20, add key 30.
    {
        let mut state = app.world_mut().resource_mut::<DemoCounter>();
        state.count = 42;
        state.visible = true;
        state.progress = 0.75;
        state.keys = vec![20, 30];
    }
    app.update();

    assert_eq!(
        app.world().entity(text_e).get::<Text>().unwrap().0,
        "Count: 42"
    );
    assert_eq!(
        app.world().entity(vis_e).get::<Node>().unwrap().display,
        Display::Flex
    );
    assert_eq!(
        app.world().entity(prog_e).get::<Node>().unwrap().width,
        Val::Percent(75.0)
    );

    let list = app
        .world()
        .entity(list_e)
        .get::<KeyedList<u32, DemoCounter>>()
        .unwrap();
    assert_eq!(list.order, vec![20, 30]);
    // Key 20 MUST be the exact same Entity (preserved across reconciliation!).
    assert_eq!(list.items[&20], row_20_before);
    assert!(!list.items.contains_key(&10));
    assert!(list.items.contains_key(&30));
}

// ── Form parity (FormFieldState / FormGroupState) ──────────────────────────

#[test]
fn form_field_force_error_and_reset_match_flutter() {
    let mut field = FormFieldState::new("email", "Email").with_value("a@example.com");

    assert!(field.is_valid_with(|_| None));
    assert!(!field.has_error());

    field.force_error(Some("forced"));
    assert!(field.has_error());
    assert_eq!(field.error.as_deref(), Some("forced"));
    assert!(
        !field.is_valid_with(|_| None),
        "a forced error makes the field invalid without running the validator"
    );
    assert!(
        !field.validate_with(|_| None),
        "forced error overrides the validator"
    );
    assert_eq!(field.error.as_deref(), Some("forced"));

    field.did_change("other@example.com");
    assert!(field.dirty && field.touched);
    field.clear_error();
    assert!(!field.has_error());
    assert!(!field.touched, "clearError resets hasInteractedByUser");
    assert!(field.force_error_text.is_some(), "clearing keeps the force");

    field.reset_to_initial();
    assert_eq!(field.value, "a@example.com");
    assert!(!field.dirty && !field.touched);
    assert!(!field.has_error(), "reset clears the visible error");
    assert!(
        field.force_error_text.is_some(),
        "reset keeps the forceErrorText property (WP-3/T25)"
    );
    assert!(
        !field.validate_with(|_| None),
        "the next validation shows the forced error again"
    );
    assert_eq!(field.error.as_deref(), Some("forced"));
    assert_eq!(field.cursor_char, field.char_len());
}

#[test]
fn form_group_autovalidate_and_save_match_flutter() {
    let invalid = FormFieldState::new("name", "");
    let mut form =
        FormGroupState::new(vec![invalid]).with_autovalidate(AutovalidateMode::OnUserInteraction);
    let required = |field: &FormFieldState| {
        if field.value.is_empty() {
            Some("required".to_string())
        } else {
            None
        }
    };

    // Untouched forms skip autovalidation.
    assert_eq!(form.validate_auto_with(required), None);
    assert!(!form.has_error());

    // Interaction enables OnUserInteraction validation.
    form.field_mut("name").unwrap().did_change("");
    assert_eq!(form.validate_auto_with(required), Some(false));
    assert_eq!(form.first_error(), Some("required"));

    // OnUserInteractionIfError only validates once an error is visible.
    let mut form = FormGroupState::new(vec![FormFieldState::new("name", "")])
        .with_autovalidate(AutovalidateMode::OnUserInteractionIfError);
    form.field_mut("name").unwrap().touched = true;
    assert_eq!(form.validate_auto_with(required), None);
    form.field_mut("name").unwrap().error = Some("required".into());
    assert_eq!(form.validate_auto_with(required), Some(false));

    // OnUnfocus validates only the blurred field.
    let mut form = FormGroupState::new(vec![
        FormFieldState::new("name", ""),
        FormFieldState::new("mail", "").with_value("x@y"),
    ])
    .with_autovalidate(AutovalidateMode::OnUnfocus);
    assert!(!form.validate_field_on_blur("name", required));
    assert_eq!(
        form.field("name").unwrap().error.as_deref(),
        Some("required")
    );
    assert!(form.field("mail").unwrap().error.is_none());

    // save_with visits every field in order.
    let mut seen = Vec::new();
    form.save_with(|field| seen.push(field.id.clone()));
    assert_eq!(seen, vec!["name", "mail"]);

    // clear_errors drops messages but keeps values.
    form.clear_errors();
    assert!(!form.has_error());
    assert_eq!(form.field("mail").unwrap().value, "x@y");
}

// ── Reactive effects (ListenableBuilder parity) ────────────────────────────

#[test]
fn reactive_effect_rebuilds_on_resource_change_only() {
    let mut app = reactive_test_app();
    let runs = Arc::new(AtomicU32::new(0));
    let (label, _effect) = {
        let mut commands = app.world_mut().commands();
        let label = commands.spawn(Text::new("initial")).id();
        let counter = Arc::clone(&runs);
        let effect = commands
            .spawn(ReactiveEffect::<DemoCounter>::new(
                move |state, commands, _entity| {
                    counter.fetch_add(1, Ordering::SeqCst);
                    commands
                        .entity(label)
                        .insert(Text::new(format!("Count: {}", state.count)));
                },
            ))
            .id();
        app.world_mut().flush();
        (label, effect)
    };

    app.update();
    assert_eq!(runs.load(Ordering::SeqCst), 1, "effect runs on add");
    assert_eq!(
        app.world().entity(label).get::<Text>().unwrap().0,
        "Count: 0"
    );

    app.world_mut().resource_mut::<DemoCounter>().count = 7;
    app.update();
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    assert_eq!(
        app.world().entity(label).get::<Text>().unwrap().0,
        "Count: 7"
    );

    app.update();
    assert_eq!(
        runs.load(Ordering::SeqCst),
        2,
        "idle frames do not re-run the effect"
    );
}

#[test]
fn reactive_builder_returns_widgets_and_replaces_the_subtree() {
    let mut app = reactive_test_app();
    app.world_mut().resource_mut::<DemoCounter>().count = 3;

    let binding = {
        let mut commands = app.world_mut().commands();
        let entity = commands
            .spawn((
                Node::default(),
                ReactiveBuilder::<DemoCounter>::new(|state, _previous| {
                    ReactiveOutput::spawn(UiText::new(format!("Count: {}", state.count)))
                }),
            ))
            .id();
        app.world_mut().flush();
        entity
    };

    let rendered = |app: &App| -> String {
        let children = app.world().entity(binding).get::<Children>().unwrap();
        let child = children.iter().copied().next().unwrap();
        app.world().entity(child).get::<Text>().unwrap().0.clone()
    };

    app.update();
    assert_eq!(rendered(&app), "Count: 3");

    app.world_mut().resource_mut::<DemoCounter>().count = 9;
    app.update();
    assert_eq!(rendered(&app), "Count: 9");
    assert_eq!(
        app.world().entity(binding).get::<Children>().unwrap().len(),
        1,
        "the previous subtree is replaced instead of appending"
    );
}

#[test]
fn keyed_list_rebuilds_rows_that_were_despawned_externally() {
    let mut app = reactive_test_app();
    {
        let mut state = app.world_mut().resource_mut::<DemoCounter>();
        state.keys = vec![1, 2];
    }

    let list = {
        let mut commands = app.world_mut().commands();
        let list = commands
            .spawn(KeyedList::<u32, DemoCounter>::new(
                |state| state.keys.clone(),
                |key, _state, commands, parent| {
                    UiText::new(format!("Row {key}")).spawn_into(commands, Some(parent))
                },
            ))
            .id();
        app.world_mut().flush();
        list
    };

    app.update();
    let (first, second) = {
        let list_state = app
            .world()
            .entity(list)
            .get::<KeyedList<u32, DemoCounter>>()
            .unwrap();
        (list_state.items[&1], list_state.items[&2])
    };
    assert_eq!(
        app.world()
            .entity(list)
            .get::<KeyedList<u32, DemoCounter>>()
            .unwrap()
            .len(),
        2
    );
    assert!(
        !app.world()
            .entity(list)
            .get::<KeyedList<u32, DemoCounter>>()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        app.world()
            .entity(list)
            .get::<KeyedList<u32, DemoCounter>>()
            .unwrap()
            .entity_for(&2),
        Some(second)
    );
    assert_eq!(app.world().entity(list).get::<Children>().unwrap().len(), 2);

    // Externally despawn a row, then force a reconcile pass.
    app.world_mut().entity_mut(first).despawn();
    app.world_mut().resource_mut::<DemoCounter>().count = 1;
    app.update();

    let rebuilt = app
        .world()
        .entity(list)
        .get::<KeyedList<u32, DemoCounter>>()
        .unwrap()
        .items[&1];
    assert_ne!(rebuilt, first, "stale row entities are rebuilt");
    assert!(app.world().get_entity(rebuilt).is_ok());
    assert_eq!(app.world().entity(list).get::<Children>().unwrap().len(), 2);
}

// ── WP-12: ReactiveOutput::Keep, Added-only reruns (R-01/R-03) ─────────────

#[test]
fn reactive_builder_keep_preserves_the_previous_child() {
    // R-01: the builder receives the previous child (Flutter's cached
    // `child` in `ListenableBuilder`) and `Keep` retains that exact entity,
    // so its state-carrying identity survives the rebuild.
    let mut app = reactive_test_app();
    app.world_mut().resource_mut::<DemoCounter>().count = 3;
    let seen_previous = Arc::new(Mutex::new(Vec::new()));
    let binding = {
        let mut commands = app.world_mut().commands();
        let seen = Arc::clone(&seen_previous);
        let entity = commands
            .spawn((
                Node::default(),
                ReactiveBuilder::<DemoCounter>::new(move |state, previous| {
                    seen.lock().unwrap().push(previous);
                    if state.count == 9 {
                        ReactiveOutput::Keep
                    } else {
                        ReactiveOutput::spawn(UiText::new(format!("Count: {}", state.count)))
                    }
                }),
            ))
            .id();
        app.world_mut().flush();
        entity
    };

    app.update();
    let first_child = app
        .world()
        .entity(binding)
        .get::<Children>()
        .unwrap()
        .iter()
        .copied()
        .next()
        .unwrap();
    assert_eq!(
        app.world().entity(first_child).get::<Text>().unwrap().0,
        "Count: 3"
    );

    // Resource changes, builder keeps: same child entity, same content.
    app.world_mut().resource_mut::<DemoCounter>().count = 9;
    app.update();
    let children = app.world().entity(binding).get::<Children>().unwrap();
    assert_eq!(children.len(), 1);
    assert_eq!(children.iter().copied().next().unwrap(), first_child);
    assert_eq!(
        app.world().entity(first_child).get::<Text>().unwrap().0,
        "Count: 3",
        "Keep leaves the previous subtree untouched"
    );

    // A Spawn decision still replaces the subtree (previous behaviour).
    app.world_mut().resource_mut::<DemoCounter>().count = 10;
    app.update();
    let replacement = app
        .world()
        .entity(binding)
        .get::<Children>()
        .unwrap()
        .iter()
        .copied()
        .next()
        .unwrap();
    assert_ne!(replacement, first_child);
    assert!(app.world().get_entity(first_child).is_err());
    assert_eq!(
        app.world().entity(replacement).get::<Text>().unwrap().0,
        "Count: 10"
    );

    // The builder saw `None` first, then the materialized child on each pass.
    assert_eq!(
        *seen_previous.lock().unwrap(),
        vec![None, Some(first_child), Some(first_child)]
    );
}

#[test]
fn reactive_added_bindings_run_without_rerunning_settled_ones() {
    // R-03: on a frame where the resource did not change, only just-added
    // bindings run — for effects and builders alike.
    let mut app = reactive_test_app();
    let effect_runs = Arc::new(AtomicU32::new(0));
    let first = {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&effect_runs);
        let effect = commands
            .spawn(ReactiveEffect::<DemoCounter>::new(
                move |_state, _commands, _entity| {
                    counter.fetch_add(1, Ordering::SeqCst);
                },
            ))
            .id();
        let builder = commands
            .spawn((
                Node::default(),
                ReactiveBuilder::<DemoCounter>::new(|_state, _previous| {
                    ReactiveOutput::spawn(UiText::new("first"))
                }),
            ))
            .id();
        app.world_mut().flush();
        (effect, builder)
    };
    app.update();
    assert_eq!(effect_runs.load(Ordering::SeqCst), 1, "effect runs on add");
    let settled_child = app
        .world()
        .entity(first.1)
        .get::<Children>()
        .unwrap()
        .iter()
        .copied()
        .next()
        .unwrap();

    // Add a second effect + builder on an idle-resource frame.
    let second_effect_runs = Arc::new(AtomicU32::new(0));
    {
        let mut commands = app.world_mut().commands();
        let counter = Arc::clone(&second_effect_runs);
        commands.spawn(ReactiveEffect::<DemoCounter>::new(
            move |_state, _commands, _entity| {
                counter.fetch_add(1, Ordering::SeqCst);
            },
        ));
        commands.spawn((
            Node::default(),
            ReactiveBuilder::<DemoCounter>::new(|_state, _previous| {
                ReactiveOutput::spawn(UiText::new("second"))
            }),
        ));
        app.world_mut().flush();
    }
    app.update();

    assert_eq!(
        second_effect_runs.load(Ordering::SeqCst),
        1,
        "new effect runs"
    );
    assert_eq!(
        effect_runs.load(Ordering::SeqCst),
        1,
        "settled effect is not re-run by a sibling's addition"
    );
    assert_eq!(
        app.world()
            .entity(first.1)
            .get::<Children>()
            .unwrap()
            .iter()
            .copied()
            .next()
            .unwrap(),
        settled_child,
        "settled builder subtree is not respawned by a sibling's addition"
    );
}

// ── WP-12: KeyedList update_item + alive check (R-02) ──────────────────────

#[test]
fn keyed_list_update_item_refreshes_surviving_rows_in_place() {
    // R-02: a data change behind a surviving key runs `update_item` on the
    // same entity (Flutter's didUpdateWidget+build on element reuse);
    // newly appearing keys are built, not updated.
    let mut app = reactive_test_app();
    app.world_mut().resource_mut::<DemoCounter>().count = 1;
    app.world_mut().resource_mut::<DemoCounter>().keys = vec![1, 2];
    let updated_keys = Arc::new(Mutex::new(Vec::new()));
    let list = {
        let mut commands = app.world_mut().commands();
        let seen = Arc::clone(&updated_keys);
        let list = commands
            .spawn(
                KeyedList::<u32, DemoCounter>::new(
                    |state| state.keys.clone(),
                    |key, state, commands, parent| {
                        UiText::new(format!("Row {key}: {}", state.count))
                            .spawn_into(commands, Some(parent))
                    },
                )
                .with_update_item(move |key, state, commands, row| {
                    seen.lock().unwrap().push(*key);
                    commands
                        .entity(row)
                        .insert(Text::new(format!("Row {key}: {}", state.count)));
                }),
            )
            .id();
        app.world_mut().flush();
        list
    };

    let row_text = |app: &App, key: u32| -> (bevy::ecs::entity::Entity, String) {
        let row = app
            .world()
            .entity(list)
            .get::<KeyedList<u32, DemoCounter>>()
            .unwrap()
            .items[&key];
        (
            row,
            app.world().entity(row).get::<Text>().unwrap().0.clone(),
        )
    };

    app.update();
    let (row1, text1) = row_text(&app, 1);
    assert_eq!(text1, "Row 1: 1");
    assert!(
        updated_keys.lock().unwrap().is_empty(),
        "the first pass builds rows; there is nothing to update yet"
    );

    // Same keys, new data behind them: rows refresh in place.
    app.world_mut().resource_mut::<DemoCounter>().count = 2;
    app.update();
    let (row1_after, text1_after) = row_text(&app, 1);
    assert_eq!(row1_after, row1, "update never changes the row entity");
    assert_eq!(text1_after, "Row 1: 2");
    assert_eq!(*updated_keys.lock().unwrap(), vec![1, 2]);

    // A brand-new key is built with current data and not fed to the updater.
    updated_keys.lock().unwrap().clear();
    {
        let mut state = app.world_mut().resource_mut::<DemoCounter>();
        state.count = 3;
        state.keys = vec![1, 2, 3];
    }
    app.update();
    assert_eq!(row_text(&app, 3).1, "Row 3: 3");
    assert_eq!(*updated_keys.lock().unwrap(), vec![1, 2]);
}

#[test]
fn keyed_list_rebuilds_externally_despawned_row_without_a_resource_change() {
    // R-02: the alive check runs before the changed gate, so an external
    // despawn is repaired on the very next frame with no resource touch.
    let mut app = reactive_test_app();
    app.world_mut().resource_mut::<DemoCounter>().keys = vec![1, 2];
    let list = {
        let mut commands = app.world_mut().commands();
        let list = commands
            .spawn(KeyedList::<u32, DemoCounter>::new(
                |state| state.keys.clone(),
                |key, _state, commands, parent| {
                    UiText::new(format!("Row {key}")).spawn_into(commands, Some(parent))
                },
            ))
            .id();
        app.world_mut().flush();
        list
    };

    app.update();
    let first = app
        .world()
        .entity(list)
        .get::<KeyedList<u32, DemoCounter>>()
        .unwrap()
        .items[&1];
    app.world_mut().entity_mut(first).despawn();
    // Deliberately no resource mutation: only the alive check can repair this.
    app.update();

    let rebuilt = app
        .world()
        .entity(list)
        .get::<KeyedList<u32, DemoCounter>>()
        .unwrap()
        .items[&1];
    assert_ne!(rebuilt, first, "the dead row is rebuilt in place");
    assert!(app.world().get_entity(rebuilt).is_ok());
    assert_eq!(app.world().entity(list).get::<Children>().unwrap().len(), 2);
}

// ── WP-12: ValueNotifier equality gate (R-05) ──────────────────────────────

#[test]
fn value_notifier_set_with_an_equal_value_skips_the_effect() {
    // R-05 / Flutter's ValueNotifier setter: a same-value write notifies
    // nobody — here, it must not even bump the resource change tick.
    let mut app = common::test_app();
    app.insert_resource(ValueNotifier::new(NotifiedCount { count: 0 }));
    let _ = app.register_reactive_resource::<ValueNotifier<NotifiedCount>>();

    let runs = Arc::new(AtomicU32::new(0));
    let label = {
        let mut commands = app.world_mut().commands();
        let label = commands.spawn(Text::new("initial")).id();
        let counter = Arc::clone(&runs);
        commands.spawn(ReactiveEffect::<ValueNotifier<NotifiedCount>>::new(
            move |state, commands, _entity| {
                counter.fetch_add(1, Ordering::SeqCst);
                commands
                    .entity(label)
                    .insert(Text::new(format!("Count: {}", state.count)));
            },
        ));
        app.world_mut().flush();
        label
    };

    app.update();
    assert_eq!(runs.load(Ordering::SeqCst), 1, "effect runs on add");

    {
        let mut notifier = app
            .world_mut()
            .resource_mut::<ValueNotifier<NotifiedCount>>();
        assert!(
            !ValueNotifier::set(&mut notifier, NotifiedCount { count: 0 }),
            "an equal set reports no change"
        );
    }
    app.update();
    assert_eq!(
        runs.load(Ordering::SeqCst),
        1,
        "an equal set does not re-run the effect"
    );

    {
        let mut notifier = app
            .world_mut()
            .resource_mut::<ValueNotifier<NotifiedCount>>();
        assert!(
            ValueNotifier::set(&mut notifier, NotifiedCount { count: 5 }),
            "a different set reports the change"
        );
        assert_eq!(notifier.get().count, 5);
    }
    app.update();
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    assert_eq!(
        app.world().entity(label).get::<Text>().unwrap().0,
        "Count: 5"
    );
}

#[test]
fn value_notifier_plain_set_value_gates_on_equality() {
    let mut notifier = ValueNotifier::new(NotifiedCount { count: 1 });
    assert!(!notifier.set_value(NotifiedCount { count: 1 }));
    assert!(notifier.set_value(NotifiedCount { count: 2 }));
    assert_eq!(notifier.count, 2, "Deref exposes the wrapped value");
    assert_eq!(notifier.into_inner().count, 2);
}

// ── WP-12: Form reset/submitted/blur correctness (FO-01..FO-03) ────────────

#[test]
fn form_reset_restores_initial_values_and_clear_all_empties() {
    // FO-01 / Flutter's FormState.reset (widgets/form.dart): reset goes back
    // to `initialValue`; emptying everything is the separate `clear_all`.
    let mut group = FormGroupState::new(vec![
        FormFieldState::new("name", "").with_value("initial"),
        FormFieldState::new("mail", "").with_value("a@example.com"),
    ]);
    group.field_mut("name").unwrap().did_change("edited");
    group
        .field_mut("mail")
        .unwrap()
        .did_change("other@example.com");

    group.reset();
    assert_eq!(group.field("name").unwrap().value, "initial");
    assert_eq!(group.field("mail").unwrap().value, "a@example.com");
    assert!(!group.field("name").unwrap().dirty);
    assert!(!group.field("name").unwrap().touched);

    group.field_mut("name").unwrap().did_change("edited again");
    group.clear_all();
    assert_eq!(group.field("name").unwrap().value, "");
    assert_eq!(group.field("mail").unwrap().value, "");
    assert!(!group.field("name").unwrap().dirty);

    // The field-level short name mirrors FormFieldState.reset the same way.
    let mut field = FormFieldState::new("name", "").with_value("initial");
    field.did_change("edited");
    field.reset();
    assert_eq!(field.value, "initial");
    assert!(!field.dirty && !field.touched);
}

#[test]
fn form_validate_with_marks_submitted() {
    // FO-02: an explicit validation pass is the submit gesture, so it sets
    // the flag (previously written only ever to `false`); reset clears it.
    let required = |field: &FormFieldState| {
        if field.value.is_empty() {
            Some("required".to_string())
        } else {
            None
        }
    };
    let mut group = FormGroupState::new(vec![FormFieldState::new("name", "")]);
    assert!(!group.submitted);

    assert!(!group.validate_with(required));
    assert!(group.submitted, "validating marks the form submitted");

    group.reset();
    assert!(!group.submitted, "reset clears the submitted flag");

    group.field_mut("name").unwrap().did_change("present");
    assert!(group.validate_with(required));
    assert!(group.submitted, "submitted is set on success too");
}

#[test]
fn form_blur_marks_touched_only_on_unfocus_or_after_an_edit() {
    // FO-03 / Flutter's onUnfocus wiring (widgets/form.dart › wrapWithFocus):
    // only the onUnfocus mode arms validation from blur alone; other modes
    // arm from edits (`didChange`), never from an untouched blur.
    let required = |field: &FormFieldState| {
        if field.value.is_empty() {
            Some("required".to_string())
        } else {
            None
        }
    };

    // OnUserInteraction + untouched blur: not touched, auto-validation idle.
    let mut group = FormGroupState::new(vec![FormFieldState::new("name", "")])
        .with_autovalidate(AutovalidateMode::OnUserInteraction);
    assert!(group.validate_field_on_blur("name", required));
    assert!(!group.field("name").unwrap().touched);
    assert_eq!(group.validate_auto_with(required), None);
    assert!(group.field("name").unwrap().error.is_none());

    // OnUserInteraction + edited (dirty) blur: touched is armed, but the
    // blur itself still does not validate in this mode.
    group.field_mut("name").unwrap().dirty = true;
    assert!(group.validate_field_on_blur("name", required));
    assert!(group.field("name").unwrap().touched);
    assert!(group.field("name").unwrap().error.is_none());
    assert_eq!(group.validate_auto_with(required), Some(false));
    assert_eq!(
        group.field("name").unwrap().error.as_deref(),
        Some("required")
    );

    // OnUnfocus + untouched blur: touched and validated by the blur.
    let mut group = FormGroupState::new(vec![FormFieldState::new("name", "")])
        .with_autovalidate(AutovalidateMode::OnUnfocus);
    assert!(!group.validate_field_on_blur("name", required));
    assert!(group.field("name").unwrap().touched);
    assert_eq!(
        group.field("name").unwrap().error.as_deref(),
        Some("required")
    );
}
