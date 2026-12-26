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

mod corner;
mod cubic;
mod feature;
mod mapping;
mod measure;
mod morph;
mod point;
mod rounded;
mod shapes;

pub use corner::CornerRounding;
pub use cubic::Cubic;
pub use feature::Feature;
pub use morph::Morph;
pub use rounded::RoundedPolygon;
pub use shapes::{calculate_scale_factor, loading_shapes};
