//! Deterministic click and interaction tests for the Material Design 3 widgets.
//!
//! The suite runs on `MinimalPlugins` plus [`Md3Plugin`] without a renderer,
//! window, or asset server. Two activation paths are exercised:
//!
//! * the semantic `Activate` entity event that every MD3 widget emits (the
//!   crate has no separate `Md3ButtonClicked` payload — a click *is*
//!   `bevy_ui_widgets::Activate`), and
//! * the real `bevy_ui_widgets::ButtonPlugin` pointer pipeline
//!   (`PointerPress` → `PointerClick` → `PointerRelease`) including the
//!   `InteractionDisabled` gate.
//!
//! Every assertion reads the ECS state after the deferred commands have been
//! flushed, so the tests do not depend on frame timing or wall-clock time.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(clippy::cast_possible_truncation, clippy::expect_used)]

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
use common::{click_pointer, observe_activate, observe_selection, observe_toggled};

#[path = "click_interactions/action_clicks.rs"]
mod action_clicks;
#[path = "click_interactions/containment_and_text.rs"]
mod containment_and_text;
#[path = "click_interactions/navigation_and_slider.rs"]
mod navigation_and_slider;
#[path = "click_interactions/selection_clicks.rs"]
mod selection_clicks;
