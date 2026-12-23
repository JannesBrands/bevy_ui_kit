//! Property-based invariant tests for pure `bevy_ui_cupertino` logic.
//!
//! Run this suite directly with:
//! `cargo test -p bevy_ui_cupertino --test property`
//!
//! Generated case counts follow proptest's `PROPTEST_CASES` environment
//! variable. Keep these tests fast and deterministic: cover panic-freedom,
//! bounds, ordering, and algebraic invariants rather than mirroring
//! implementation details.

#[path = "property/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "property/refresh.rs"]
mod refresh;

#[path = "property/slider.rs"]
mod slider;
