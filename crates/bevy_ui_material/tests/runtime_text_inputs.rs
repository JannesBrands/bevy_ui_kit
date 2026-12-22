//! Deterministic runtime interaction tests for the Material Design 3 text
//! inputs: [`Md3TextField`] (`Md3TextFieldState`) and [`Md3Search`]
//! (`Md3SearchState`).
//!
//! The suite runs on `MinimalPlugins` plus [`Md3Plugin`] without a renderer,
//! window, or asset server, so it exercises the *production* `Update` systems
//! of the crate: the pointer observer `on_text_input_click`, the keyboard
//! editor `handle_text_field_keyboard_system`, the visual mirror
//! `sync_text_field_visuals_system`, the clear-action visibility and observers,
//! the search-view reconcile `sync_search_view_system`, the search-view
//! transition `animate_search_view_system`, the native-buffer bridge
//! `sync_native_text_input_system`, the platform IME bridge
//! `bridge_ime_state_system`, the label/hover/counter transition
//! `animate_text_field_visuals_system`, and the accessibility focus-ring
//! systems.
//!
//! Time never comes from the wall clock: the app installs
//! `TimeUpdateStrategy::ManualDuration(...)` and [`tick`] advances exactly one
//! explicit step per frame. The label transition uses Flutter's 167 ms
//! `fastOutSlowIn` controller, the hint fade 20 ms, the filled-container
//! hover tint 15 ms, and the search-view push/pop `Long4` (600 ms); Reduced
//! Motion resolves all of them in their end state. The stepper/table/list
//! transition tests at the bottom of this file exercise their T074
//! colour/opacity contracts alongside the text-input suites.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
// `deprecated`: the field_ime suite deliberately exercises the
// Md3ImeState host shim until its planned 0.2.0 removal (WP-5/T17).
#![allow(
    deprecated,
    clippy::expect_used,
    clippy::items_after_statements,
    clippy::module_name_repetitions,
    clippy::option_if_let_else,
    clippy::panic,
    clippy::too_many_lines
)]
// Test prose quotes widget names such as `TextField` and `SearchBar` verbatim.
#![allow(clippy::doc_markdown)]

#[allow(
    dead_code,
    missing_docs,
    clippy::expect_used,
    clippy::must_use_candidate,
    clippy::panic,
    clippy::redundant_pub_crate,
    unreachable_pub,
    clippy::unwrap_used
)]
#[path = "common/mod.rs"]
mod common;
// This suite uses the no-press click variant: recording
// `PickingInteraction::Pressed`/`Hovered` would leak hover state into the
// border-colour assertions (the field treats a synthetic click as resting
// unfocused input until a real hover arrives).
use common::{
    click_pointer_no_press as click_pointer, hit_data, keyboard_input, observe_text_changed,
    observe_text_submitted, pointer, press_logical_key, tick, write_key,
};

use bevy::app::App;
use std::time::Duration;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::input::ButtonInput;
use bevy::input::keyboard::{Key, KeyCode};
use bevy::input_focus::{FocusCause, InputFocus};

use bevy::picking::events::{PointerClick, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;

use bevy_ui_material::components::text_inputs::{Md3SearchState, Md3TextFieldState};

/// Tolerance for every floating-point comparison.
const EPSILON: f32 = 1e-3;

/// Sets [`InputFocus`] with the given cause and lets the focus systems settle.
fn focus(app: &mut App, entity: Entity, cause: FocusCause) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, cause);
    tick(app, Duration::ZERO);
    tick(app, Duration::ZERO);
}

/// Clears [`InputFocus`] and lets the focus systems settle.
fn blur(app: &mut App) {
    app.world_mut().resource_mut::<InputFocus>().clear();
    tick(app, Duration::ZERO);
    tick(app, Duration::ZERO);
}

/// Mutates the text field state of `entity` directly.
fn with_field_state(app: &mut App, entity: Entity, change: impl FnOnce(&mut Md3TextFieldState)) {
    let mut state = app
        .world_mut()
        .get_mut::<Md3TextFieldState>(entity)
        .expect("text field state");
    change(&mut state);
}

/// Mutates the search state of `entity` directly.
fn with_search_state(app: &mut App, entity: Entity, change: impl FnOnce(&mut Md3SearchState)) {
    let mut state = app
        .world_mut()
        .get_mut::<Md3SearchState>(entity)
        .expect("search state");
    change(&mut state);
}

/// Returns every descendant of `root` in depth-first order.
fn descendants(app: &App, root: Entity) -> Vec<Entity> {
    let world = app.world();
    let mut collected = Vec::new();
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        let Some(list) = world.entity(entity).get::<Children>() else {
            continue;
        };
        for child in list.iter().copied() {
            collected.push(child);
            stack.push(child);
        }
    }
    collected
}

/// Returns the first descendant of `root` that carries the marker `M`.
fn find_marked<M: Component>(app: &App, root: Entity) -> Option<Entity> {
    descendants(app, root)
        .into_iter()
        .find(|entity| app.world().entity(*entity).get::<M>().is_some())
}

/// Presses `Ctrl+A` through the modifier resource and runs one frame.
fn press_select_all(app: &mut App) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ControlLeft);
    write_key(
        app,
        keyboard_input(KeyCode::KeyA, Key::Character("a".into())),
    );
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::ControlLeft);
}

/// Presses `key_code` while `modifiers` are held, then releases them.
fn press_with_modifiers(app: &mut App, key_code: KeyCode, logical_key: Key, modifiers: &[KeyCode]) {
    for modifier in modifiers {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(*modifier);
    }
    press_logical_key(app, key_code, logical_key);
    for modifier in modifiers {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(*modifier);
    }
}

/// Presses the clear button's glyph and reproduces the pointer-focus steal a
/// full picking host performs on that press.
///
/// The parity driver feeds real window events, so the press lands on the
/// glyph text child, `PointerFocusPlugin` requests focus for it, and the
/// `TabIndex` resolver focuses the clear button itself. The headless app used
/// here has no `PointerFocusPlugin`, so the focus move is applied explicitly
/// after the press, followed by the frames the driver waits between press
/// and release.
fn press_clear_glyph(app: &mut App, glyph: Entity, button: Entity) {
    app.world_mut().trigger(PointerPress {
        entity: glyph,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        count: 1,
    });
    app.update();
    focus(app, button, FocusCause::Pressed);
}

/// Releases a press started by [`press_clear_glyph`]: the click and release
/// are triggered on the glyph, exactly what picking synthesizes for a press
/// that started there.
fn release_clear_glyph(app: &mut App, glyph: Entity) {
    app.world_mut().trigger(PointerClick {
        entity: glyph,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
        duration: Duration::ZERO,
        count: 1,
    });
    app.update();
    app.world_mut().trigger(PointerRelease {
        entity: glyph,
        pointer: pointer(),
        button: PointerButton::Primary,
        hit: hit_data(),
    });
    app.update();
}

#[path = "runtime_text_inputs/decorations_and_cross_widget.rs"]
mod decorations_and_cross_widget;
#[path = "runtime_text_inputs/field_editing.rs"]
mod field_editing;
#[path = "runtime_text_inputs/field_focus.rs"]
mod field_focus;
#[path = "runtime_text_inputs/field_ime.rs"]
mod field_ime;
#[path = "runtime_text_inputs/field_transitions_and_clear.rs"]
mod field_transitions_and_clear;
#[path = "runtime_text_inputs/floating_labels.rs"]
mod floating_labels;
#[path = "runtime_text_inputs/found_text_wp8_insert.rs"]
mod found_text_wp8_insert;
#[path = "runtime_text_inputs/found_text_wp9_a11y.rs"]
mod found_text_wp9_a11y;
#[path = "runtime_text_inputs/md_inputs_found_wp2.rs"]
mod md_inputs_found_wp2;
#[path = "runtime_text_inputs/md_inputs_wp12.rs"]
mod md_inputs_wp12;
#[allow(unreachable_pub)]
#[path = "runtime_text_inputs/md_inputs_wp1_native_sync.rs"]
mod md_inputs_wp1_native_sync;
#[path = "runtime_text_inputs/md_inputs_wp23_13.rs"]
mod md_inputs_wp23_13;
#[path = "runtime_text_inputs/md_inputs_wp26_9.rs"]
mod md_inputs_wp26_9;
#[path = "runtime_text_inputs/md_inputs_wp28_1.rs"]
mod md_inputs_wp28_1;
#[path = "runtime_text_inputs/md_inputs_wp29_1.rs"]
mod md_inputs_wp29_1;
#[path = "runtime_text_inputs/md_inputs_wp30_1.rs"]
mod md_inputs_wp30_1;
#[path = "runtime_text_inputs/md_inputs_wp4.rs"]
mod md_inputs_wp4;
#[path = "runtime_text_inputs/md_inputs_wp5.rs"]
mod md_inputs_wp5;
#[path = "runtime_text_inputs/md_inputs_wp5_counter.rs"]
mod md_inputs_wp5_counter;
#[path = "runtime_text_inputs/md_inputs_wp7_caret_visibility.rs"]
mod md_inputs_wp7_caret_visibility;
#[path = "runtime_text_inputs/md_nav_wp9.rs"]
mod md_nav_wp9;
#[path = "runtime_text_inputs/outlined_notch_geometry.rs"]
mod outlined_notch_geometry;
#[path = "runtime_text_inputs/search_animation_and_clear.rs"]
mod search_animation_and_clear;
#[path = "runtime_text_inputs/search_core.rs"]
mod search_core;
#[path = "runtime_text_inputs/visual_navigation.rs"]
mod visual_navigation;
#[path = "runtime_text_inputs/wp10_native_projection.rs"]
mod wp10_native_projection;
#[path = "runtime_text_inputs/wp18_listbox.rs"]
mod wp18_listbox;
#[path = "runtime_text_inputs/wp28_1_found_text.rs"]
mod wp28_1_found_text;
#[path = "runtime_text_inputs/wp28_1_search_barrier.rs"]
mod wp28_1_search_barrier;
#[path = "runtime_text_inputs/wp29_1_found_text.rs"]
mod wp29_1_found_text;
#[path = "runtime_text_inputs/wp29_1_search_barrier_route.rs"]
mod wp29_1_search_barrier_route;
