//! Plugin-agnostic headless test helpers shared by the design-system
//! integration suites.
//!
//! This module is only compiled with the `test-support` Cargo feature
//! (enable it from a consuming crate's `[dev-dependencies]`). It carries
//! the helpers that used to be duplicated in each crate's
//! `tests/common/mod.rs`: deterministic clock stepping, entity and
//! component readers, pointer driving, keyboard helpers, and small
//! assertion utilities. App constructors stay with the consuming crate
//! because each suite pins its own plugin set.
//!
//! Two clock spellings exist because the suites never agreed on one:
//! [`tick`] takes a [`Duration`] (the MD3 and Cupertino harnesses),
//! while [`tick_secs`] takes whole fractional seconds (the foundation
//! harness). Each crate's `common` module keeps its historical
//! signature and delegates to one of the two.

#![allow(
    clippy::missing_panics_doc,
    reason = "every helper here is a test assertion/reader; panicking on a \
              failed expectation is the documented contract, per-fn Panics \
              sections would only repeat it"
)]

use std::any::TypeId;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bevy::app::{App, Update};
use bevy::camera::NormalizedRenderTarget;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::schedule::{IntoSystemSet, Schedules, SystemSet};
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::{ButtonInput, ButtonState};
use bevy::math::Vec2;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick, PointerPress, PointerRelease};
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::prelude::EntityEvent;
use bevy::time::TimeUpdateStrategy;
use bevy::ui::widget::Text;
use bevy::ui::{ComputedNode, Node, UiGlobalTransform, Val};

use crate::IntoUiElement;

/// Advances `app` by exactly `step` for one frame, then freezes the
/// clock again so later bare `update()` calls see a zero delta.
pub fn tick(app: &mut App, step: Duration) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
}

/// Advances `app` by exactly `secs` for one frame, then freezes the
/// clock again. The foundation harness's spelling of [`tick`].
pub fn tick_secs(app: &mut App, secs: f32) {
    tick(app, Duration::from_secs_f32(secs));
}

/// Runs [`tick`] for `frames` consecutive steps of `step` each.
pub fn tick_n(app: &mut App, step: Duration, frames: usize) {
    for _ in 0..frames {
        tick(app, step);
    }
}

/// Advances the clock by `seconds` and runs one frame, leaving that
/// `ManualDuration` installed (a following bare `app.update()` advances
/// by the same step again). Prefer [`tick`] for one-shot steps.
pub fn pump(app: &mut App, seconds: f32) {
    *app.world_mut().resource_mut::<TimeUpdateStrategy>() =
        TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(seconds));
    app.update();
}

/// Applies queued commands and runs one frame so sync systems settle.
pub fn settle(app: &mut App) {
    app.world_mut().flush();
    app.update();
}

/// Returns a clone of the UI node of `entity`.
#[must_use]
#[allow(clippy::expect_used)]
pub fn node(app: &App, entity: Entity) -> Node {
    app.world()
        .get::<Node>(entity)
        .expect("entity should have a Node")
        .clone()
}

/// Returns the direct children of `entity` (empty when it has none or
/// is gone).
#[must_use]
pub fn children_of(app: &App, entity: Entity) -> Vec<Entity> {
    app.world()
        .get::<Children>(entity)
        .map_or_else(Vec::new, |children| children.iter().copied().collect())
}

/// Returns every transitive child of `root` in depth-first order.
#[must_use]
pub fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let mut result = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        for child in children_of(app, entity) {
            result.push(child);
            stack.push(child);
        }
    }
    result
}

/// Returns every descendant of `root` that carries `C`.
#[must_use]
pub fn descendants_with<C: Component>(app: &App, root: Entity) -> Vec<Entity> {
    descendants(app, root)
        .into_iter()
        .filter(|entity| app.world().get::<C>(*entity).is_some())
        .collect()
}

/// Returns the first descendant of `root` that carries `C`.
#[must_use]
pub fn find_descendant_with<C: Component>(app: &App, root: Entity) -> Option<Entity> {
    descendants(app, root)
        .into_iter()
        .find(|entity| app.world().get::<C>(*entity).is_some())
}

/// Collects every entity carrying `C`.
#[must_use]
pub fn entities<C: Component>(app: &mut App) -> Vec<Entity> {
    let mut query = app.world_mut().query_filtered::<Entity, With<C>>();
    let world = app.world();
    query.iter(world).collect()
}

/// Returns the only entity carrying `C`.
#[must_use]
pub fn single<C: Component>(app: &mut App) -> Entity {
    let found = entities::<C>(app);
    assert_eq!(
        found.len(),
        1,
        "expected exactly one {}",
        std::any::type_name::<C>()
    );
    found[0]
}

/// Counts the entities carrying the marker `C`.
#[must_use]
pub fn marker_count<C: Component>(app: &mut App) -> usize {
    entities::<C>(app).len()
}

/// Returns the first entity in the world that carries `C`.
#[must_use]
#[allow(clippy::expect_used)]
pub fn find_component<C: Component>(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<C>>();
    let world = &*world;
    query
        .iter(world)
        .next()
        .expect("component entity should exist")
}

/// Returns the text content of `entity`, or `None` when it carries no
/// [`Text`].
#[must_use]
pub fn text_content(app: &App, entity: Entity) -> Option<String> {
    app.world().get::<Text>(entity).map(|text| text.0.clone())
}

/// Collects every text in the subtree below `root`.
#[must_use]
pub fn texts_under(app: &App, root: Entity) -> Vec<String> {
    let mut texts = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Some(text) = text_content(app, entity) {
            texts.push(text);
        }
        stack.extend(children_of(app, entity));
    }
    texts
}

/// Returns the first text child of `entity`.
#[must_use]
#[allow(clippy::expect_used)]
pub fn text_child(app: &App, entity: Entity) -> Entity {
    app.world()
        .get::<Children>(entity)
        .expect("children")
        .iter()
        .copied()
        .find(|child| app.world().get::<Text>(*child).is_some())
        .expect("text child")
}

/// Returns `true` when any descendant of `root` renders exactly
/// `expected` (the root itself is not inspected).
#[must_use]
pub fn has_text(app: &App, root_entity: Entity, expected: &str) -> bool {
    let mut stack = children_of(app, root_entity);
    while let Some(entity) = stack.pop() {
        if app
            .world()
            .get::<Text>(entity)
            .is_some_and(|text| text.0 == expected)
        {
            return true;
        }
        stack.extend(children_of(app, entity));
    }
    false
}

/// Returns the first descendant text node whose content equals
/// `needle` (the root itself is not inspected).
#[must_use]
pub fn find_text(app: &App, root_entity: Entity, needle: &str) -> Option<Entity> {
    let mut stack = children_of(app, root_entity);
    while let Some(entity) = stack.pop() {
        if app
            .world()
            .get::<Text>(entity)
            .is_some_and(|text| text.0 == needle)
        {
            return Some(entity);
        }
        stack.extend(children_of(app, entity));
    }
    None
}

/// Clones one component off `entity`.
#[must_use]
#[allow(clippy::panic)]
pub fn component_of<C: Component + Clone>(app: &App, entity: Entity) -> C {
    app.world()
        .get::<C>(entity)
        .unwrap_or_else(|| panic!("entity {entity:?} has {}", std::any::type_name::<C>()))
        .clone()
}

/// Clones one component off `entity`; the MD3 harness's name for
/// [`component_of`].
#[must_use]
pub fn component<C: Component + Clone>(app: &App, entity: Entity) -> C {
    component_of(app, entity)
}

/// Spawns a bare container that can act as a widget parent.
#[must_use]
pub fn root(app: &mut App) -> Entity {
    app.world_mut().spawn(Node::default()).id()
}

/// Spawns a bare (component-less) container that can act as a widget
/// parent.
#[must_use]
pub fn spawn_parent(app: &mut App) -> Entity {
    app.world_mut().spawn_empty().id()
}

/// Spawns an element as a root and flushes the command queue.
#[must_use]
#[allow(clippy::drop_non_drop)]
pub fn spawn_root(app: &mut App, element: impl IntoUiElement) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = element.spawn_into(&mut commands, None);
    drop(commands);
    app.world_mut().flush();
    entity
}

/// Laid-out size of an entity in logical pixels.
#[must_use]
#[allow(clippy::expect_used)]
pub fn computed_size(app: &App, entity: Entity) -> Vec2 {
    let computed = app
        .world()
        .entity(entity)
        .get::<ComputedNode>()
        .expect("laid-out node");
    computed.size() * computed.inverse_scale_factor()
}

/// Global centre of an entity, from the real layout pass.
#[must_use]
#[allow(clippy::expect_used)]
pub fn global_centre(app: &App, entity: Entity) -> Vec2 {
    app.world()
        .entity(entity)
        .get::<UiGlobalTransform>()
        .expect("global transform")
        .to_scale_angle_translation()
        .2
        * app
            .world()
            .entity(entity)
            .get::<ComputedNode>()
            .expect("laid-out node")
            .inverse_scale_factor()
}

/// Asserts two floats agree within `tolerance`.
pub fn assert_close(actual: f32, expected: f32, tolerance: f32, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: expected {expected}, got {actual}"
    );
}

/// Asserts two 2D points agree within `tolerance` on both axes.
pub fn assert_point_close(actual: Vec2, expected: Vec2, tolerance: f32, what: &str) {
    assert!(
        (actual.x - expected.x).abs() <= tolerance && (actual.y - expected.y).abs() <= tolerance,
        "{what}: expected {expected}, got {actual}"
    );
}

/// Returns `true` when `actual` is within `tol` of `expected`.
#[must_use]
pub fn close_enough(actual: f32, expected: f32, tol: f32) -> bool {
    (actual - expected).abs() <= tol
}

/// Asserts `value` is a pixel length close to `expected` (within 1e-3).
#[track_caller]
#[allow(
    clippy::panic,
    reason = "test-support assertion helper; panicking is the failure signal"
)]
pub fn assert_px(value: Val, expected: f32) {
    let Val::Px(actual) = value else {
        panic!("expected a pixel length, got {value:?}");
    };
    assert!(
        (actual - expected).abs() < 1e-3,
        "expected {expected} px, got {actual} px"
    );
}

/// Asserts `value` is a percentage within 0.01 of `expected`.
#[track_caller]
#[allow(
    clippy::panic,
    reason = "test-support assertion helper; panicking is the failure signal"
)]
pub fn assert_percent(value: Val, expected: f32) {
    match value {
        Val::Percent(percent) => assert!(
            (percent - expected).abs() < 0.01,
            "expected {expected} %, got {percent} %"
        ),
        other => panic!("expected a percentage value, got {other:?}"),
    }
}

/// Reads a `Val::Px` value as a plain float.
#[must_use]
#[allow(clippy::panic)]
pub fn px(value: Val) -> f32 {
    match value {
        Val::Px(px) => px,
        other => panic!("expected Val::Px, got {other:?}"),
    }
}

/// Extracts the numeric payload of a `Val::Percent`.
#[must_use]
#[allow(clippy::panic)]
pub fn percent(value: Val) -> f32 {
    match value {
        Val::Percent(percent) => percent,
        other => panic!("expected Val::Percent, got {other:?}"),
    }
}

/// Compares two angles modulo a full turn (`Rot2` normalizes into
/// `(-pi, pi]`, so a half turn reads back as `-pi`).
#[must_use]
pub fn angle_close(actual: f32, expected: f32, tolerance: f32) -> bool {
    let delta = (actual - expected).rem_euclid(std::f32::consts::TAU);
    delta.min(std::f32::consts::TAU - delta) <= tolerance
}

/// Returns `true` when two colours agree within 1e-3 per sRGB channel.
#[must_use]
pub fn color_close(actual: Color, expected: Color) -> bool {
    let actual = actual.to_srgba();
    let expected = expected.to_srgba();
    close_enough(actual.red, expected.red, 1e-3)
        && close_enough(actual.green, expected.green, 1e-3)
        && close_enough(actual.blue, expected.blue, 1e-3)
        && close_enough(actual.alpha, expected.alpha, 1e-3)
}

/// Builds a pointer for the headless pointer-event pipeline at `(8, 8)`.
#[must_use]
pub fn pointer() -> Pointer {
    pointer_at(Vec2::new(8.0, 8.0))
}

/// Builds a pointer at an explicit logical position.
#[must_use]
pub fn pointer_at(position: Vec2) -> Pointer {
    Pointer::new(
        PointerId::Mouse,
        Location {
            target: NormalizedRenderTarget::None {
                width: 1280,
                height: 720,
            },
            position,
        },
    )
}

/// Builds a minimal hit description for direct pointer events.
#[must_use]
pub fn hit_data() -> HitData {
    HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
}

/// Drives `PointerPress` through the stock button observer, recording
/// the pressed picking state first (skipped when the entity does not
/// exist yet, so queued spawns still receive the event stream).
pub fn press_pointer(app: &mut App, entity: Entity) {
    press_pointer_inner(app, entity, true);
}

/// Shared body of [`press_pointer`] and [`click_pointer_no_press`]:
/// optionally records the pressed picking state, then triggers
/// `PointerPress` and runs one frame.
fn press_pointer_inner(app: &mut App, entity: Entity, record_pressed: bool) {
    if record_pressed && app.world().get_entity(entity).is_ok() {
        app.world_mut()
            .entity_mut(entity)
            .insert(PickingInteraction::Pressed);
    }
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
}

/// Releases the pointer while it keeps hovering the widget.
pub fn release_pointer(app: &mut App, entity: Entity) {
    if app.world().get_entity(entity).is_ok() {
        app.world_mut()
            .entity_mut(entity)
            .insert(PickingInteraction::Hovered);
    }
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
}

/// Triggers `PointerRelease` without touching `PickingInteraction`.
fn release_pointer_no_press(app: &mut App, entity: Entity) {
    app.world_mut().trigger(PointerRelease {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
}

/// Simulates a full click: press, click, and release.
pub fn click_pointer(app: &mut App, entity: Entity) {
    press_pointer(app, entity);
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
    release_pointer(app, entity);
}

/// Like [`click_pointer`], but never mutates `PickingInteraction`.
pub fn click_pointer_no_press(app: &mut App, entity: Entity) {
    press_pointer_inner(app, entity, false);
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
    release_pointer_no_press(app, entity);
}

/// Observes `Event` on `entity` and returns the shared collector of
/// clones.
#[allow(clippy::expect_used)]
pub fn collect<Event>(app: &mut App, entity: Entity) -> Arc<Mutex<Vec<Event>>>
where
    Event: EntityEvent + Clone,
{
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    app.world_mut()
        .entity_mut(entity)
        .observe(move |event: On<Event>| {
            sink.lock().expect("event sink").push((*event).clone());
        });
    events
}

/// Ensures a `ButtonInput<KeyCode>` resource exists (the press helpers
/// own the buffer because `MinimalPlugins` may not install one in
/// every suite).
fn ensure_key_input(app: &mut App) {
    if !app.world().contains_resource::<ButtonInput<KeyCode>>() {
        app.world_mut()
            .insert_resource(ButtonInput::<KeyCode>::default());
    }
}

/// Presses `key` through `ButtonInput` for exactly one frame, then
/// clears the edge (`clear()`: `just_pressed`/`just_released`, leaving
/// `pressed`).
pub fn press_key(app: &mut App, key: KeyCode) {
    ensure_key_input(app);
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
    }
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
}

/// Presses `key` (with `ShiftLeft` first when `shift`) for exactly one
/// frame, then fully resets the buffer (`reset_all()`).
pub fn press_key_chord(app: &mut App, key: KeyCode, shift: bool) {
    ensure_key_input(app);
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if shift {
            keys.press(KeyCode::ShiftLeft);
        }
        keys.press(key);
    }
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
}

/// Replaces the keyboard state with one frame that presses all of
/// `keys` (no post-frame clear; the next call resets first).
pub fn press_keys(app: &mut App, keys: &[KeyCode]) {
    ensure_key_input(app);
    {
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        input.reset_all();
        for key in keys {
            input.press(*key);
        }
    }
    app.update();
}

/// Builds a pressed keyboard message for the logical-key path.
#[must_use]
pub const fn keyboard_input(key_code: KeyCode, logical_key: Key) -> KeyboardInput {
    KeyboardInput {
        key_code,
        logical_key,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    }
}

/// Queues one keyboard message, panicking when the buffer is missing.
pub fn write_key(app: &mut App, key: KeyboardInput) {
    assert!(
        app.world_mut().write_message(key).is_some(),
        "keyboard message buffer is not registered"
    );
}

/// Presses `key_code`/`logical_key` through the `KeyboardInput`
/// message stream and runs one frame.
pub fn press_logical_key(app: &mut App, key_code: KeyCode, logical_key: Key) {
    write_key(app, keyboard_input(key_code, logical_key));
    app.update();
}

/// Types `text` one character at a time through the message stream
/// and runs one frame.
pub fn type_text(app: &mut App, text: &str) {
    for character in text.chars() {
        let buffer = character.to_string();
        write_key(
            app,
            keyboard_input(KeyCode::KeyA, Key::Character(buffer.as_str().into())),
        );
    }
    app.update();
}

/// Systems of the `Update` schedule that write one of `components`, which the
/// system `reader` uses, without a defined order between the two. Runs one
/// frame, which builds the schedule.
///
/// Bevy only knows the names of the systems with its `debug` feature.
#[allow(clippy::expect_used)]
pub fn unordered_writers<M>(
    app: &mut App,
    reader: impl IntoSystemSet<M>,
    components: &[TypeId],
) -> Vec<String> {
    app.update();
    let reader = reader.into_system_set().intern();
    let schedules = app.world().resource::<Schedules>();
    let schedule = schedules
        .get(Update)
        .expect("the app has an Update schedule");
    let systems: HashMap<_, _> = schedule.systems().expect("the schedule is built").collect();
    let reader = systems
        .iter()
        .find(|(_, system)| system.default_system_sets().contains(&reader))
        .map(|(key, _)| *key)
        .expect("the reader is registered");
    let infos = app.world().components();
    schedule
        .graph()
        .conflicting_systems()
        .iter()
        .filter(|(_, _, conflicts)| {
            conflicts
                .iter()
                .filter_map(|id| infos.get_info(*id)?.type_id())
                .any(|id| components.contains(&id))
        })
        .filter_map(|(a, b, _)| match reader {
            key if key == *a => Some(b),
            key if key == *b => Some(a),
            _ => None,
        })
        .map(|key| systems[key].name().to_string())
        .collect()
}
