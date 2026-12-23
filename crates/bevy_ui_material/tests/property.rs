//! Property-based invariant tests for pure `bevy_ui_material` logic.
//!
//! Run this suite directly with:
//! `cargo test -p bevy_ui_material --test property`
//!
//! Generated case counts follow proptest's `PROPTEST_CASES` environment
//! variable. Keep these tests fast and deterministic: cover panic-freedom,
//! bounds, ordering, and algebraic invariants rather than mirroring
//! implementation details.

#[path = "property/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "property/slider_state.rs"]
mod slider_state;

#[path = "property/snackbar.rs"]
mod snackbar;
