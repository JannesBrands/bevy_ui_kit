//! Portions of this file are a port of androidx graphics-shapes.
//! Copyright The Android Open Source Project, Apache-2.0.
//! See `THIRD_PARTY_NOTICES.md` in the crate root.

use bevy::math::Vec2;

use super::cubic::Cubic;

/// A group of cubics: a straight edge between corners, or a corner
/// (convex or concave) rounding one vertex.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Feature {
    /// A corner rounding `cubics` at a vertex.
    Corner {
        /// Whether the corner is convex.
        convex: bool,
        /// Curves forming the corner.
        cubics: Vec<Cubic>,
    },
    /// A straight edge between corners.
    Edge {
        /// Curves forming the edge (one straight cubic).
        cubics: Vec<Cubic>,
    },
}

impl Feature {
    /// Curves forming this feature.
    #[must_use]
    pub(crate) fn cubics(&self) -> &[Cubic] {
        match self {
            Self::Corner { cubics, .. } | Self::Edge { cubics } => cubics,
        }
    }

    /// Whether this is a corner feature.
    #[must_use]
    pub(crate) const fn is_corner(&self) -> bool {
        matches!(self, Self::Corner { .. })
    }

    /// Convexity for corners (`false` for edges).
    #[must_use]
    pub(crate) const fn is_convex(&self) -> bool {
        matches!(self, Self::Corner { convex: true, .. })
    }

    /// Applies `f` to all curve points.
    #[must_use]
    pub(crate) fn transformed(&self, f: impl Fn(Vec2) -> Vec2) -> Self {
        let cubics = self.cubics().iter().map(|c| c.transformed(&f)).collect();
        match self {
            Self::Corner { convex, .. } => Self::Corner {
                convex: *convex,
                cubics,
            },
            Self::Edge { .. } => Self::Edge { cubics },
        }
    }

    /// Midpoint between the first anchor and the last anchor: the point
    /// used to measure feature distances when matching morphs.
    #[must_use]
    pub(crate) fn representative_point(&self) -> Vec2 {
        let cubics = self.cubics();
        match (cubics.first(), cubics.last()) {
            (Some(first), Some(last)) => (first.anchor0() + last.anchor1()) * 0.5,
            _ => Vec2::ZERO,
        }
    }
}
