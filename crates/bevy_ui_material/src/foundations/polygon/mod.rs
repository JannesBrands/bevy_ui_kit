//! Rounded polygons, cubics, feature matching and morphs.
//!
//! Portions of this module are a port of androidx graphics-shapes.
//! Copyright The Android Open Source Project, Apache-2.0.
//! See `THIRD_PARTY_NOTICES.md` in the crate root.
//!
//! Only the parts needed to build and morph the loading indicator's
//! seven shapes live here: rounded polygons with per-vertex rounding and
//! smoothing, star/circle constructors, transforms and bounds, cubic
//! measuring, feature matching, and morph matching by outline progress.

#![allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the crate and the lint `unreachable_pub` forbids plain `pub`"
)]

mod corner;
mod cubic;
mod feature;
mod mapping;
mod measure;
mod morph;
mod point;
mod rounded;
mod shapes;

pub(crate) use cubic::Cubic;
pub(crate) use morph::Morph;
pub(crate) use shapes::{calculate_scale_factor, loading_shapes};
