//! Headless integration tests for the Material Design 3 foundations, colour
//! contrast, context elevation, runtime theme switching, and the observer-driven
//! ripple/shape-morph state machines.
//!
//! Everything runs on `MinimalPlugins` without a renderer, window, asset server,
//! or GPU. That is exactly the environment the Layer-3 effects must tolerate.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::expect_used,
    clippy::float_cmp_const,
    clippy::panic,
    clippy::unwrap_used
)]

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

use bevy_ui_material::Md3Theme;

/// Overwrites the theme resource for a test.
fn set_theme(app: &mut App, update: impl FnOnce(&mut Md3Theme)) {
    let mut theme = app.world_mut().resource_mut::<Md3Theme>();
    update(&mut theme);
}

#[path = "foundations_and_contrast/baseline_scheme.rs"]
mod baseline_scheme;
#[path = "foundations_and_contrast/colour_and_contrast.rs"]
mod colour_and_contrast;
#[path = "foundations_and_contrast/focus_and_runtime_scales.rs"]
mod focus_and_runtime_scales;
#[path = "foundations_and_contrast/motion_and_typography.rs"]
mod motion_and_typography;
#[path = "foundations_and_contrast/scheme_variants.rs"]
mod scheme_variants;
#[cfg(feature = "serde")]
#[path = "foundations_and_contrast/serde_roundtrip.rs"]
mod serde_roundtrip;
#[path = "foundations_and_contrast/theme_runtime.rs"]
mod theme_runtime;
