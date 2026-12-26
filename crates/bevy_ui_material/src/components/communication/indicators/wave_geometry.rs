//! Shared constants for the wavy progress tracks and rings.
#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items live in a private submodule and are re-exported at the facade with their original restricted visibility"
)]

/// Number of dots painting an Expressive wavy circular ring.
pub(crate) const CIRCULAR_WAVE_DOT_COUNT: usize = 24;

/// Number of radial lobes in the wavy circular radius wave (`sin(5θ)`).
pub(super) const CIRCULAR_WAVE_LOBES: f32 = 5.0;

/// Nominal track width in `dp` sampled by a wavy linear spawn.
pub(super) const WAVY_LINEAR_NOMINAL_WIDTH_DP: f32 = 180.0;

/// Number of dots sampled across [`WAVY_LINEAR_NOMINAL_WIDTH_DP`] at spawn.
pub(super) const WAVY_LINEAR_NOMINAL_DOT_COUNT: usize = 45;
