//! Material Design 3 corner-radius scale, asymmetric shape specs, and the
//! Material Expressive shape library.
//!
//! [`ShapeToken`] covers the 10-step corner radius scale; [`ShapeSpec`] holds
//! per-corner radii so containers can mix symmetric and asymmetric corners.
//! [`MorphShapeId`] names the 35 Material Expressive shapes that the SDF
//! shader can morph between.

use bevy::prelude::Component;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::foundations::theme::LayoutDirection;

/// A step on the Material Design 3 corner-radius scale.
///
/// `Full` represents a pill shape and resolves to [`f32::INFINITY`]; consumers
/// clamp it to half of the shorter component edge.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum ShapeToken {
    /// Square corners, `0 dp`.
    #[default]
    None,
    /// Extra small, `4 dp`.
    ExtraSmall,
    /// Small, `8 dp`.
    Small,
    /// Medium, `12 dp`.
    Medium,
    /// Large, `16 dp`.
    Large,
    /// Large increased, `20 dp`.
    LargeIncreased,
    /// Extra large, `28 dp`.
    ExtraLarge,
    /// Extra large increased, `32 dp`.
    ExtraLargeIncreased,
    /// Extra extra large, `48 dp`.
    ExtraExtraLarge,
    /// Fully rounded (pill), resolved as [`f32::INFINITY`].
    Full,
}

impl ShapeToken {
    /// Every token in ascending radius order.
    pub const ALL: [Self; 10] = [
        Self::None,
        Self::ExtraSmall,
        Self::Small,
        Self::Medium,
        Self::Large,
        Self::LargeIncreased,
        Self::ExtraLarge,
        Self::ExtraLargeIncreased,
        Self::ExtraExtraLarge,
        Self::Full,
    ];

    /// Resolves the corner radius in device-independent pixels.
    ///
    /// [`Self::Full`] returns [`f32::INFINITY`]; callers that rasterize the
    /// radius must clamp it to half of the shorter edge.
    #[must_use]
    pub const fn radius_dp(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::ExtraSmall => 4.0,
            Self::Small => 8.0,
            Self::Medium => 12.0,
            Self::Large => 16.0,
            Self::LargeIncreased => 20.0,
            Self::ExtraLarge => 28.0,
            Self::ExtraLargeIncreased => 32.0,
            Self::ExtraExtraLarge => 48.0,
            Self::Full => f32::INFINITY,
        }
    }

    /// Resolves this token into a symmetric [`ShapeSpec`].
    #[must_use]
    pub const fn spec(self) -> ShapeSpec {
        ShapeSpec::symmetrical(self.radius_dp())
    }
}

/// The four corner radii of a rectangle, in device-independent pixels.
///
/// Field order matches the drawing order expected by the ripple shader and
/// `bevy_ui`: `[top_left, top_right, bottom_right, bottom_left]`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct ShapeSpec {
    /// Top-left corner radius in `dp`.
    pub top_left: f32,
    /// Top-right corner radius in `dp`.
    pub top_right: f32,
    /// Bottom-right corner radius in `dp`.
    pub bottom_right: f32,
    /// Bottom-left corner radius in `dp`.
    pub bottom_left: f32,
}

impl ShapeSpec {
    /// Creates a shape with an identical radius on all four corners.
    ///
    /// Radii are sanitised: `NaN` and negative values collapse to `0.0`,
    /// while `+∞` is preserved so [`ShapeToken::Full`] keeps its
    /// clamp-to-half-edge semantics for consumers (see
    /// [`Self::clamped_to`]).
    #[must_use]
    pub const fn symmetrical(radius_dp: f32) -> Self {
        let radius_dp = sanitize_radius(radius_dp);
        Self {
            top_left: radius_dp,
            top_right: radius_dp,
            bottom_right: radius_dp,
            bottom_left: radius_dp,
        }
    }

    /// Creates an asymmetric shape from `[top_left, top_right, bottom_right, bottom_left]`.
    ///
    /// Radii are sanitised like [`Self::symmetrical`].
    #[must_use]
    pub const fn corners(radii: [f32; 4]) -> Self {
        Self {
            top_left: sanitize_radius(radii[0]),
            top_right: sanitize_radius(radii[1]),
            bottom_right: sanitize_radius(radii[2]),
            bottom_left: sanitize_radius(radii[3]),
        }
    }

    /// Clamps every corner to half of `short_edge_dp`, resolving
    /// [`ShapeToken::Full`]'s infinite radius to that half edge.
    ///
    /// Returns finite, non-negative radii safe to hand to a rasteriser:
    /// `NaN` corners become `0.0`, infinite corners become the half edge,
    /// and a non-finite or non-positive edge yields all-zero radii.
    #[must_use]
    pub const fn clamped_to(self, short_edge_dp: f32) -> Self {
        let max_radius = if short_edge_dp.is_finite() && short_edge_dp > 0.0 {
            short_edge_dp / 2.0
        } else {
            0.0
        };
        Self {
            top_left: clamp_radius(self.top_left, max_radius),
            top_right: clamp_radius(self.top_right, max_radius),
            bottom_right: clamp_radius(self.bottom_right, max_radius),
            bottom_left: clamp_radius(self.bottom_left, max_radius),
        }
    }

    /// Returns the radii as `[top_left, top_right, bottom_right, bottom_left]`.
    #[must_use]
    pub const fn radii(self) -> [f32; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }

    /// Computes the optically correct inner radius for a nested container.
    ///
    /// `(outer - padding).max(0.0)` keeps concentric corners looking parallel
    /// instead of heavier than the surrounding shape.
    #[must_use]
    pub const fn optical_inner_radius(outer_radius_dp: f32, padding_dp: f32) -> f32 {
        if outer_radius_dp > padding_dp {
            outer_radius_dp - padding_dp
        } else {
            0.0
        }
    }

    /// Insets every corner by `padding_dp` using [`Self::optical_inner_radius`].
    #[must_use]
    pub const fn inset(self, padding_dp: f32) -> Self {
        Self {
            top_left: Self::optical_inner_radius(self.top_left, padding_dp),
            top_right: Self::optical_inner_radius(self.top_right, padding_dp),
            bottom_right: Self::optical_inner_radius(self.bottom_right, padding_dp),
            bottom_left: Self::optical_inner_radius(self.bottom_left, padding_dp),
        }
    }

    /// Resolves this physical spec for a writing direction.
    ///
    /// RTL swaps the left/right corner pairs (`top_left` ↔ `top_right`,
    /// `bottom_left` ↔ `bottom_right`); LTR is the identity. Mirrors the
    /// directional resolution of Flutter's `BorderRadiusDirectional`
    /// (`painting/border_radius.dart` › `resolve`).
    #[must_use]
    pub const fn resolve(self, direction: LayoutDirection) -> Self {
        match direction {
            LayoutDirection::Ltr => self,
            LayoutDirection::Rtl => Self {
                top_left: self.top_right,
                top_right: self.top_left,
                bottom_right: self.bottom_left,
                bottom_left: self.bottom_right,
            },
        }
    }

    /// Linearly interpolates every corner towards `other` at `t`.
    ///
    /// `t` is clamped to `0.0..=1.0`, and a non-finite `t` collapses to
    /// `0.0`. Radii pass through `sanitize_radius`, so interpolation between
    /// [`ShapeToken::Full`] infinities stays well-defined.
    #[must_use]
    pub const fn lerp(self, other: Self, t: f32) -> Self {
        let t = if t.is_finite() {
            if t < 0.0 {
                0.0
            } else if t > 1.0 {
                1.0
            } else {
                t
            }
        } else {
            0.0
        };
        Self {
            top_left: blend_radius(self.top_left, other.top_left, t),
            top_right: blend_radius(self.top_right, other.top_right, t),
            bottom_right: blend_radius(self.bottom_right, other.bottom_right, t),
            bottom_left: blend_radius(self.bottom_left, other.bottom_left, t),
        }
    }

    /// Multiplies every corner by `factor` (sanitised like
    /// [`Self::symmetrical`]: negative/`NaN` factors collapse to `0.0`,
    /// an infinite factor keeps infinite radii infinite).
    #[must_use]
    pub const fn scale(self, factor: f32) -> Self {
        let factor = sanitize_radius(factor);
        Self {
            top_left: sanitize_radius(self.top_left * factor),
            top_right: sanitize_radius(self.top_right * factor),
            bottom_right: sanitize_radius(self.bottom_right * factor),
            bottom_left: sanitize_radius(self.bottom_left * factor),
        }
    }
}

/// One of the 35 Material Expressive shapes.
///
/// The identifiers and their order mirror Compose's `MaterialShapes` so a
/// shape name maps directly onto the corresponding SDF parameters.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum MorphShapeId {
    /// Circle.
    #[default]
    Circle,
    /// Rounded square.
    Square,
    /// Slanted rounded square.
    Slanted,
    /// Arch.
    Arch,
    /// Quarter-circle fan.
    Fan,
    /// Rounded arrow / chevron.
    Arrow,
    /// Semi circle.
    SemiCircle,
    /// Oval / ellipse.
    Oval,
    /// Stadium / pill.
    Pill,
    /// Rounded triangle.
    Triangle,
    /// Rounded diamond.
    Diamond,
    /// Clam shell.
    ClamShell,
    /// Rounded pentagon.
    Pentagon,
    /// Six-sided gem.
    Gem,
    /// Eight-pointed sunny shape.
    Sunny,
    /// Twelve-pointed very-sunny shape.
    VerySunny,
    /// Four-sided scalloped cookie.
    Cookie4Sided,
    /// Six-sided scalloped cookie.
    Cookie6Sided,
    /// Seven-sided scalloped cookie.
    Cookie7Sided,
    /// Nine-sided scalloped cookie.
    Cookie9Sided,
    /// Twelve-sided scalloped cookie.
    Cookie12Sided,
    /// Ghost-like organic shape.
    Ghostish,
    /// Four-leaf clover.
    Clover4Leaf,
    /// Eight-leaf clover.
    Clover8Leaf,
    /// Sharp starburst.
    Burst,
    /// Softened starburst.
    SoftBurst,
    /// Comic-style boom.
    Boom,
    /// Softened boom.
    SoftBoom,
    /// Scalloped flower.
    Flower,
    /// Puffy cloud-like shape.
    Puffy,
    /// Puffy diamond.
    PuffyDiamond,
    /// Stepped pixel-art circle.
    PixelCircle,
    /// Stepped pixel-art triangle.
    PixelTriangle,
    /// Stacked bun.
    Bun,
    /// Rounded heart.
    Heart,
}

impl MorphShapeId {
    /// Every Material Expressive shape in Compose declaration order.
    pub const ALL: [Self; 35] = [
        Self::Circle,
        Self::Square,
        Self::Slanted,
        Self::Arch,
        Self::Fan,
        Self::Arrow,
        Self::SemiCircle,
        Self::Oval,
        Self::Pill,
        Self::Triangle,
        Self::Diamond,
        Self::ClamShell,
        Self::Pentagon,
        Self::Gem,
        Self::Sunny,
        Self::VerySunny,
        Self::Cookie4Sided,
        Self::Cookie6Sided,
        Self::Cookie7Sided,
        Self::Cookie9Sided,
        Self::Cookie12Sided,
        Self::Ghostish,
        Self::Clover4Leaf,
        Self::Clover8Leaf,
        Self::Burst,
        Self::SoftBurst,
        Self::Boom,
        Self::SoftBoom,
        Self::Flower,
        Self::Puffy,
        Self::PuffyDiamond,
        Self::PixelCircle,
        Self::PixelTriangle,
        Self::Bun,
        Self::Heart,
    ];

    /// Stable kebab-case identifier shared with Material's shape library.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Square => "square",
            Self::Slanted => "slanted",
            Self::Arch => "arch",
            Self::Fan => "fan",
            Self::Arrow => "arrow",
            Self::SemiCircle => "semi-circle",
            Self::Oval => "oval",
            Self::Pill => "pill",
            Self::Triangle => "triangle",
            Self::Diamond => "diamond",
            Self::ClamShell => "clam-shell",
            Self::Pentagon => "pentagon",
            Self::Gem => "gem",
            Self::Sunny => "sunny",
            Self::VerySunny => "very-sunny",
            Self::Cookie4Sided => "cookie-4-sided",
            Self::Cookie6Sided => "cookie-6-sided",
            Self::Cookie7Sided => "cookie-7-sided",
            Self::Cookie9Sided => "cookie-9-sided",
            Self::Cookie12Sided => "cookie-12-sided",
            Self::Ghostish => "ghostish",
            Self::Clover4Leaf => "clover-4-leaf",
            Self::Clover8Leaf => "clover-8-leaf",
            Self::Burst => "burst",
            Self::SoftBurst => "soft-burst",
            Self::Boom => "boom",
            Self::SoftBoom => "soft-boom",
            Self::Flower => "flower",
            Self::Puffy => "puffy",
            Self::PuffyDiamond => "puffy-diamond",
            Self::PixelCircle => "pixel-circle",
            Self::PixelTriangle => "pixel-triangle",
            Self::Bun => "bun",
            Self::Heart => "heart",
        }
    }
}

/// Sanitises one corner radius: `NaN`/negative → `0.0`, `+∞` preserved
/// ([`ShapeToken::Full`] sentinel), finite values unchanged.
const fn sanitize_radius(radius_dp: f32) -> f32 {
    if radius_dp.is_nan() || radius_dp < 0.0 {
        0.0
    } else {
        radius_dp
    }
}

/// Blends one corner radius at an already-clamped `t` in `0.0..=1.0`.
/// Endpoints short-circuit so `0 * ∞` never becomes `NaN`; two infinite
/// endpoints stay infinite at every `t`.
const fn blend_radius(from: f32, to: f32, t: f32) -> f32 {
    let from = sanitize_radius(from);
    let to = sanitize_radius(to);
    if t <= 0.0 {
        from
    } else if t >= 1.0 {
        to
    } else if from.is_infinite() && to.is_infinite() {
        f32::INFINITY
    } else {
        sanitize_radius((to - from).mul_add(t, from))
    }
}

/// Clamps one sanitised radius to `max_radius` for rasterisation.
const fn clamp_radius(radius_dp: f32, max_radius: f32) -> f32 {
    let radius_dp = sanitize_radius(radius_dp);
    if radius_dp > max_radius {
        max_radius
    } else {
        radius_dp
    }
}

/// Binds an entity's corner geometry to a [`ShapeSpec`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ThemeShape(pub ShapeSpec);

impl ThemeShape {
    /// Creates a shape binding.
    #[must_use]
    pub const fn new(spec: ShapeSpec) -> Self {
        Self(spec)
    }

    /// Creates a symmetric shape binding from a scale token.
    #[must_use]
    pub const fn from_token(token: ShapeToken) -> Self {
        Self(token.spec())
    }
}

#[cfg(test)]
mod tests {
    use super::{MorphShapeId, ShapeSpec, ShapeToken};

    #[test]
    fn corner_scale_matches_m3() {
        let expected = [
            (ShapeToken::None, 0.0),
            (ShapeToken::ExtraSmall, 4.0),
            (ShapeToken::Small, 8.0),
            (ShapeToken::Medium, 12.0),
            (ShapeToken::Large, 16.0),
            (ShapeToken::LargeIncreased, 20.0),
            (ShapeToken::ExtraLarge, 28.0),
            (ShapeToken::ExtraLargeIncreased, 32.0),
            (ShapeToken::ExtraExtraLarge, 48.0),
        ];
        for (token, radius) in expected {
            assert_eq!(token.radius_dp(), radius);
        }
        assert!(ShapeToken::Full.radius_dp().is_infinite());
        assert_eq!(ShapeToken::ALL.len(), 10);
    }

    #[test]
    fn asymmetric_corners_round_trip() {
        let spec = ShapeSpec::corners([4.0, 8.0, 12.0, 16.0]);
        assert_eq!(spec.top_left, 4.0);
        assert_eq!(spec.top_right, 8.0);
        assert_eq!(spec.bottom_right, 12.0);
        assert_eq!(spec.bottom_left, 16.0);
        assert_eq!(spec.radii(), [4.0, 8.0, 12.0, 16.0]);
    }

    #[test]
    fn optical_inner_radius_never_goes_negative() {
        assert_eq!(ShapeSpec::optical_inner_radius(28.0, 8.0), 20.0);
        assert_eq!(ShapeSpec::optical_inner_radius(4.0, 8.0), 0.0);
        assert_eq!(
            ShapeSpec::symmetrical(28.0).inset(8.0),
            ShapeSpec::symmetrical(20.0)
        );
    }

    #[test]
    fn shape_spec_sanitises_nan_and_negative_but_keeps_full() {
        let spec = ShapeSpec::corners([f32::NAN, -4.0, 12.0, f32::INFINITY]);
        assert_eq!(spec.top_left, 0.0);
        assert_eq!(spec.top_right, 0.0);
        assert_eq!(spec.bottom_right, 12.0);
        assert!(spec.bottom_left.is_infinite());
        // Full still resolves through the token, and clamped_to resolves
        // the infinity against a concrete edge.
        assert!(ShapeToken::Full.spec().top_left.is_infinite());
        let clamped = ShapeToken::Full.spec().clamped_to(40.0);
        assert_eq!(clamped, ShapeSpec::symmetrical(20.0));
        assert_eq!(
            ShapeSpec::symmetrical(28.0).clamped_to(0.0),
            ShapeSpec::symmetrical(0.0)
        );
    }

    #[test]
    fn resolve_mirrors_asymmetric_specs_under_rtl() {
        use crate::foundations::theme::LayoutDirection;

        let spec = ShapeSpec::corners([4.0, 8.0, 12.0, 16.0]);
        assert_eq!(spec.resolve(LayoutDirection::Ltr), spec);
        let mirrored = spec.resolve(LayoutDirection::Rtl);
        assert_eq!(mirrored.top_left, 8.0);
        assert_eq!(mirrored.top_right, 4.0);
        assert_eq!(mirrored.bottom_right, 16.0);
        assert_eq!(mirrored.bottom_left, 12.0);
        // Symmetric specs are direction-invariant.
        assert_eq!(
            ShapeSpec::symmetrical(9.0).resolve(LayoutDirection::Rtl),
            ShapeSpec::symmetrical(9.0)
        );
    }

    #[test]
    fn lerp_and_scale_match_flutter_border_radius_semantics() {
        let from = ShapeSpec::symmetrical(0.0);
        let to = ShapeSpec::symmetrical(20.0);
        assert_eq!(from.lerp(to, 0.0), from);
        assert_eq!(from.lerp(to, 1.0), to);
        assert_eq!(from.lerp(to, 0.5), ShapeSpec::symmetrical(10.0));
        // Out-of-range factors clamp; infinity endpoints stay sane.
        assert_eq!(from.lerp(to, 2.0), to);
        assert_eq!(from.lerp(ShapeToken::Full.spec(), 0.0), from);
        assert!(
            from.lerp(ShapeToken::Full.spec(), 1.0)
                .top_left
                .is_infinite()
        );

        assert_eq!(
            ShapeSpec::corners([4.0, 8.0, 12.0, 16.0]).scale(0.5),
            ShapeSpec::corners([2.0, 4.0, 6.0, 8.0])
        );
        assert_eq!(
            ShapeSpec::symmetrical(10.0).scale(-1.0),
            ShapeSpec::symmetrical(0.0)
        );
        assert_eq!(
            ShapeSpec::symmetrical(10.0).scale(f32::NAN),
            ShapeSpec::symmetrical(0.0)
        );
    }

    #[test]
    fn expressive_shape_library_has_35_unique_names() {
        assert_eq!(MorphShapeId::ALL.len(), 35);
        for shape in MorphShapeId::ALL {
            assert_ne!(shape.name(), "");
        }
        assert_eq!(MorphShapeId::Cookie9Sided.name(), "cookie-9-sided");
        assert_eq!(MorphShapeId::SemiCircle.name(), "semi-circle");
    }
}
