//! Property-based invariant tests for pure `bevy_ui_foundation` logic.
//!
//! Run this suite directly with:
//! `cargo test -p bevy_ui_foundation --test property`
//!
//! Generated case counts follow proptest's `PROPTEST_CASES` environment
//! variable. Keep these tests fast and deterministic: cover panic-freedom,
//! bounds, ordering, and algebraic invariants rather than mirroring
//! implementation details.

#[path = "property/helpers.rs"]
#[allow(clippy::redundant_pub_crate)]
mod helpers;
#[path = "property/motion.rs"]
mod motion;

#[path = "property/native_text.rs"]
mod native_text;

#[path = "property/numeric.rs"]
mod numeric;

#[path = "property/scroll.rs"]
mod scroll;

#[path = "property/text_edit.rs"]
mod text_edit;

#[path = "property/text_edit_filter.rs"]
mod text_edit_filter;
