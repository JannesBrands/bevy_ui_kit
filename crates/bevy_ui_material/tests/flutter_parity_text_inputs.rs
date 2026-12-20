//! 1:1 parity port of the Flutter `material_ui` 1.12.0 text input tests.
//!
//! Mirrors official Flutter widget tests for `TextField`, `InputDecorator`,
//! `TextFormField`, `Md3Search`, and `Autocomplete`. Every test cites the
//! Flutter file it ports. All ported cases are active.
//!
//! The harness mirrors `tests/components_text_inputs.rs`: `MinimalPlugins`
//! plus `Md3Plugin`, no renderer, window, or asset server.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(clippy::module_name_repetitions)]
// Test prose quotes Flutter widget names such as `TextField` verbatim.
#![allow(clippy::doc_markdown)]
#![allow(clippy::expect_used, clippy::option_if_let_else, clippy::panic)]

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

use bevy::app::App;

use bevy::ecs::entity::Entity;

use bevy::input_focus::{FocusCause, InputFocus};

/// Tolerance for every floating-point comparison.
const EPSILON: f32 = 1e-3;

/// Requests keyboard focus for `entity` and runs one frame.
fn focus(app: &mut App, entity: Entity) {
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(entity, FocusCause::Pressed);
    app.update();
}

#[path = "flutter_parity_text_inputs/editing_limits.rs"]
mod editing_limits;
#[path = "flutter_parity_text_inputs/field_containers.rs"]
mod field_containers;
#[path = "flutter_parity_text_inputs/field_decoration_details.rs"]
mod field_decoration_details;
#[path = "flutter_parity_text_inputs/search_and_autocomplete.rs"]
mod search_and_autocomplete;
