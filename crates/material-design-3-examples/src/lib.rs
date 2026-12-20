//! Interactive gallery and parity interaction driver support.
//!
//! The gallery lives in this library crate so the `gallery` example binary
//! and the `parity_interaction_driver` example binary share exactly one
//! source of the gallery layout (via a normal dependency on this crate)
//! instead of the driver textually including a generated copy of the
//! gallery source through a build script.

pub mod gallery;
