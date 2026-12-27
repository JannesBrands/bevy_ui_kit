//! Headless integration tests for Material Design 3 layout and geometry.
//!
//! The suite runs on `MinimalPlugins` plus [`Md3Plugin`] without a renderer,
//! window, asset server, or GPU. It asserts the concrete `bevy_ui` `Node`
//! dimensions, the adaptive breakpoint resolutions, RTL mirroring, elevation
//! shadows, theme-context escalation, and the scroll/virtual-list invariants
//! directly on the ECS data.

// Tests assert on exact state and use expect/panic, so the lints below are allowed crate-wide.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::expect_used,
    clippy::float_cmp_const,
    clippy::panic,
    clippy::similar_names,
    clippy::too_many_lines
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

/// Tolerance for the decimal layout arithmetic.
const TOLERANCE: f32 = 1e-4;

#[path = "layout_geometry/adaptive_scaffolds.rs"]
mod adaptive_scaffolds;
#[path = "layout_geometry/canonical_runtime.rs"]
mod canonical_runtime;
#[path = "layout_geometry/containment_and_navigation_geometry.rs"]
mod containment_and_navigation_geometry;
#[path = "layout_geometry/groups_and_text_scale.rs"]
mod groups_and_text_scale;
#[path = "layout_geometry/scaffold_footer.rs"]
mod scaffold_footer;
#[path = "layout_geometry/theme_and_elevation.rs"]
mod theme_and_elevation;
#[path = "layout_geometry/touch_targets.rs"]
mod touch_targets;
