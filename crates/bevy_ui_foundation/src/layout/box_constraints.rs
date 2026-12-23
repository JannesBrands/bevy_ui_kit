//! Box-constraint algebra.
//!
//! Pure [`BoxConstraints`] value type mirroring Flutter's
//! `rendering/box.dart` (`BoxConstraints`): normalization, deflation,
//! tightening/enforcement, aspect-ratio-preserving sizing, infinite-axis
//! queries, copy-with replacement, and the scaling/remainder operators.
//!
//! This module holds no widgets and touches no ECS state; the sizing
//! widgets that consume the type live in [`super::constraints`].

use super::{SafeAreaInsets, max_extent_val, min_extent_val, ordered_extents, sanitize_extent};
use crate::core::UiStyle;
use bevy::math::Vec2;

/// Clamps a sanitized extent into an already-normalized interval, mirroring
/// Flutter's `clampDouble` for the `constrain`/`enforce`/`tighten` family.
const fn clamp_extent(value: f32, min: f32, max: f32) -> f32 {
    let value = sanitize_extent(value);
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// Euclidean remainder of one bound, mirroring Dart's `%` operator: the
/// result lies in `0.0..|divisor|` for a non-zero divisor. Rust's `%`
/// keeps the dividend's sign, so a negative remainder is lifted by one
/// divisor magnitude; `NaN` (infinite dividend or zero divisor) passes
/// through untouched for [`BoxConstraints::new`] to assert/sanitize.
const fn euclidean_remainder(value: f32, divisor: f32) -> f32 {
    let remainder = value % divisor;
    if remainder < 0.0 {
        remainder + divisor.abs()
    } else {
        remainder
    }
}

/// Returns whether an extent is valid constructor input: not `NaN` and
/// not negative (positive infinity stays legal for unbounded extents),
/// mirroring the NaN/negative halves of Flutter's `debugAssertIsValid`
/// (`rendering/box.dart:565-599`). Deliberately simplified per WP-1/C26:
/// `min > max` is *not* asserted, because [`BoxConstraints::new`] stays
/// normalizing for the internal callers that rely on it; the ordering
/// half of `debugAssertIsValid` is recovered by that normalization.
const fn valid_extent(value: f32) -> bool {
    !value.is_nan() && value >= 0.0
}

/// One axis of [`BoxConstraints::tight_for_finite`]: a finite extent is
/// tight, everything else (`None`, infinite, non-finite) is loose.
const fn tight_finite_axis(value: Option<f32>) -> (f32, f32) {
    match value {
        Some(value) if value.is_finite() => (value, value),
        _ => (0.0, f32::INFINITY),
    }
}

/// Additional box constraints, mirroring Flutter's `BoxConstraints`.
///
/// Extents are non-negative; unbounded extents use [`f32::INFINITY`].
/// [`crate::layout::ConstrainedBox`] and
/// [`crate::layout::Container::constraints`] translate them into Bevy's
/// `min_width`/`max_width`/`min_height`/`max_height`. An infinite minimum maps to
/// `100%` ("fill the parent"), an infinite maximum maps to `auto`.
///
/// The fields stay public for compatibility, so a struct literal can bypass
/// [`Self::new`] and hold non-normalized extents (`min > max`, negatives,
/// `NaN`). Every operation here normalizes its inputs first (Flutter's
/// `normalize`: minima clamp to `>= 0.0`, maxima rise to at least the
/// minimum), and `apply_to` normalizes before writing a style.
///
/// Only direct field reads on a hand-built literal can observe the raw
/// values; call [`Self::normalize`] to sanitize those explicitly.
///
/// [`Self::new`], the `with_*` setters, and [`Self::copy_with`] additionally
/// assert in debug builds that their extent arguments are neither `NaN`
/// nor negative (positive infinity is legal), mirroring Flutter's
/// `debugAssertIsValid` (`rendering/box.dart:565-599`); in release builds
/// such arguments sanitize and order like ordinary invalid extents.
///
/// The `min > max` half of Flutter's validity check is deliberately not
/// asserted: `new` stays normalizing (maxima rise to minima) because
/// internal callers rely on that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxConstraints {
    /// Minimum width.
    pub min_width: f32,
    /// Maximum width.
    pub max_width: f32,
    /// Minimum height.
    pub min_height: f32,
    /// Maximum height.
    pub max_height: f32,
}

impl Default for BoxConstraints {
    fn default() -> Self {
        Self::new(0.0, f32::INFINITY, 0.0, f32::INFINITY)
    }
}

impl BoxConstraints {
    /// Strict Flutter-parity constructor (`BoxConstraints.debugAssertIsValid`,
    /// `rendering/box.dart:565-599`; LAYOUT-04).
    ///
    /// Unlike [`Self::new`]'s normalizing constructor, this rejects
    /// inverted axes (`min > max`), negative extents, and `NaN` by
    /// returning `None`; positive infinity stays legal. `None` is the
    /// non-panicking equivalent of Flutter's debug assertion for parity
    /// tests and hosts that want to validate hand-built constraints
    /// before feeding them through [`Self::normalize`].
    #[must_use]
    pub fn try_new(
        min_width: f32,
        max_width: f32,
        min_height: f32,
        max_height: f32,
    ) -> Option<Self> {
        if valid_extent(min_width)
            && valid_extent(max_width)
            && valid_extent(min_height)
            && valid_extent(max_height)
            && min_width <= max_width
            && min_height <= max_height
        {
            Some(Self {
                min_width,
                max_width,
                min_height,
                max_height,
            })
        } else {
            None
        }
    }

    /// Whether these constraints pass Flutter's `debugAssertIsValid`
    /// checks for a non-applied box constraint set (no `NaN`, minima
    /// non-negative, `min <= max` per axis; `isAppliedConstraint` is
    /// deliberately not checked, LAYOUT-04).
    #[must_use]
    pub const fn is_strictly_valid(self) -> bool {
        self.min_width >= 0.0
            && self.min_width <= self.max_width
            && self.min_height >= 0.0
            && self.min_height <= self.max_height
    }

    /// Creates constraints, ordering and sanitizing each axis.
    ///
    /// Debug builds assert that no extent is `NaN` or negative (positive
    /// infinity is allowed), mirroring Flutter's `debugAssertIsValid`
    /// (`rendering/box.dart:565-599`); unlike Flutter's raw constructor,
    /// `min > max` is normalized away instead of asserted (see the type
    /// docs; [`Self::try_new`] is the strict parity constructor).
    #[must_use]
    pub const fn new(min_width: f32, max_width: f32, min_height: f32, max_height: f32) -> Self {
        debug_assert!(
            valid_extent(min_width)
                && valid_extent(max_width)
                && valid_extent(min_height)
                && valid_extent(max_height),
            "BoxConstraints extents must not be NaN or negative (positive infinity is allowed)"
        );
        let (min_width, max_width) = ordered_extents(min_width, max_width);
        let (min_height, max_height) = ordered_extents(min_height, max_height);
        Self {
            min_width,
            max_width,
            min_height,
            max_height,
        }
    }

    /// Creates tight constraints for an explicit width and height.
    #[must_use]
    pub const fn tight(width: f32, height: f32) -> Self {
        Self::new(width, width, height, height)
    }

    /// Creates tight constraints for the provided extents, unbounded when `None`.
    #[must_use]
    pub fn tight_for(width: Option<f32>, height: Option<f32>) -> Self {
        let (min_width, max_width) = width.map_or((0.0, f32::INFINITY), |width| (width, width));
        let (min_height, max_height) =
            height.map_or((0.0, f32::INFINITY), |height| (height, height));
        Self::new(min_width, max_width, min_height, max_height)
    }

    /// Creates constraints that fill the parent on both axes.
    #[must_use]
    pub const fn expand() -> Self {
        Self::tight(f32::INFINITY, f32::INFINITY)
    }

    /// Creates expanding constraints per axis, mirroring Flutter's
    /// `BoxConstraints.expand({width, height})`: a given axis is tight at
    /// that extent and an omitted axis is tight at infinity (fill the
    /// parent when applied to a node).
    #[must_use]
    pub const fn expand_for(width: Option<f32>, height: Option<f32>) -> Self {
        let width = match width {
            Some(width) => width,
            None => f32::INFINITY,
        };
        let height = match height {
            Some(height) => height,
            None => f32::INFINITY,
        };
        Self::tight(width, height)
    }

    /// Creates tight constraints for finite extents, mirroring Flutter's
    /// `BoxConstraints.tightForFinite`: an infinite (or omitted) extent is
    /// loose (`0.0..=∞`) instead of tight infinity like [`Self::tight_for`].
    #[must_use]
    pub const fn tight_for_finite(width: Option<f32>, height: Option<f32>) -> Self {
        let (min_width, max_width) = tight_finite_axis(width);
        let (min_height, max_height) = tight_finite_axis(height);
        Self::new(min_width, max_width, min_height, max_height)
    }

    /// Creates loose constraints from zero to the given extents.
    #[must_use]
    pub const fn loose(width: f32, height: f32) -> Self {
        Self::new(0.0, width, 0.0, height)
    }

    /// Returns normalized constraints, mirroring Flutter's `normalize()`:
    /// minima clamp to `>= 0.0` and each maximum rises to at least its
    /// minimum, so `min_width: 100.0, max_width: 90.0` becomes tight `100.0`.
    #[must_use]
    pub const fn normalize(self) -> Self {
        let (min_width, max_width) = ordered_extents(self.min_width, self.max_width);
        let (min_height, max_height) = ordered_extents(self.min_height, self.max_height);
        Self {
            min_width,
            max_width,
            min_height,
            max_height,
        }
    }

    /// Returns whether the extents are normalized (`0.0 <= min <= max` per
    /// axis), mirroring Flutter's `isNormalized`.
    #[must_use]
    pub const fn is_normalized(self) -> bool {
        self.min_width >= 0.0
            && self.min_width <= self.max_width
            && self.min_height >= 0.0
            && self.min_height <= self.max_height
    }

    /// Returns a normalized copy with the minimum width replaced, mirroring
    /// Flutter's `copyWith(minWidth: ...)`. Asserts in debug that the
    /// replacement is not `NaN`/negative, like [`Self::new`].
    #[must_use]
    pub const fn with_min_width(mut self, min_width: f32) -> Self {
        debug_assert!(
            valid_extent(min_width),
            "BoxConstraints with_min_width must not be NaN or negative"
        );
        self.min_width = min_width;
        self.normalize()
    }

    /// Returns a normalized copy with the maximum width replaced, mirroring
    /// Flutter's `copyWith(maxWidth: ...)`. Asserts in debug that the
    /// replacement is not `NaN`/negative, like [`Self::new`].
    #[must_use]
    pub const fn with_max_width(mut self, max_width: f32) -> Self {
        debug_assert!(
            valid_extent(max_width),
            "BoxConstraints with_max_width must not be NaN or negative"
        );
        self.max_width = max_width;
        self.normalize()
    }

    /// Returns a normalized copy with the minimum height replaced, mirroring
    /// Flutter's `copyWith(minHeight: ...)`. Asserts in debug that the
    /// replacement is not `NaN`/negative, like [`Self::new`].
    #[must_use]
    pub const fn with_min_height(mut self, min_height: f32) -> Self {
        debug_assert!(
            valid_extent(min_height),
            "BoxConstraints with_min_height must not be NaN or negative"
        );
        self.min_height = min_height;
        self.normalize()
    }

    /// Returns a normalized copy with the maximum height replaced, mirroring
    /// Flutter's `copyWith(maxHeight: ...)`. Asserts in debug that the
    /// replacement is not `NaN`/negative, like [`Self::new`].
    #[must_use]
    pub const fn with_max_height(mut self, max_height: f32) -> Self {
        debug_assert!(
            valid_extent(max_height),
            "BoxConstraints with_max_height must not be NaN or negative"
        );
        self.max_height = max_height;
        self.normalize()
    }

    /// Returns a normalized copy with the given fields replaced, mirroring
    /// Flutter's `copyWith({minWidth, maxWidth, minHeight, maxHeight})`
    /// (`rendering/box.dart:185-197`): a `None` field keeps the current
    /// (normalized) value.
    ///
    /// Replacements go through [`Self::new`], so they assert in debug when
    /// `NaN`/negative and the result is normalized (a raised minimum lifts
    /// its maximum), exactly like Flutter's `BoxConstraints` construction
    /// after substitution.
    #[must_use]
    pub const fn copy_with(
        self,
        min_width: Option<f32>,
        max_width: Option<f32>,
        min_height: Option<f32>,
        max_height: Option<f32>,
    ) -> Self {
        let this = self.normalize();
        let min_width = match min_width {
            Some(value) => value,
            None => this.min_width,
        };
        let max_width = match max_width {
            Some(value) => value,
            None => this.max_width,
        };
        let min_height = match min_height {
            Some(value) => value,
            None => this.min_height,
        };
        let max_height = match max_height {
            Some(value) => value,
            None => this.max_height,
        };
        Self::new(min_width, max_width, min_height, max_height)
    }

    /// Returns constraints deflated by the given horizontal and vertical
    /// edge totals, mirroring Flutter's `deflate(EdgeInsets)`: each minimum
    /// drops by its total (floored at `0.0`) and each maximum drops by its
    /// total without falling below the deflated minimum.
    #[must_use]
    pub const fn deflate(self, horizontal: f32, vertical: f32) -> Self {
        let this = self.normalize();
        let horizontal = sanitize_extent(horizontal);
        let vertical = sanitize_extent(vertical);
        let min_width = (this.min_width - horizontal).max(0.0);
        let min_height = (this.min_height - vertical).max(0.0);
        Self {
            min_width,
            max_width: (this.max_width - horizontal).max(min_width),
            min_height,
            max_height: (this.max_height - vertical).max(min_height),
        }
    }

    /// Returns constraints with the minimum requirements removed, mirroring
    /// Flutter's `loosen()`.
    #[must_use]
    pub const fn loosen(self) -> Self {
        let this = self.normalize();
        Self::new(0.0, this.max_width, 0.0, this.max_height)
    }

    /// Alias of [`Self::loosen`] under Flutter's `loosened()` name.
    #[must_use]
    pub const fn loosened(self) -> Self {
        self.loosen()
    }

    /// Returns constraints deflated by the given [`SafeAreaInsets`]
    /// totals, mirroring Flutter's `deflate(EdgeInsets)`: the horizontal
    /// total is `left + right`, the vertical total is `top + bottom`.
    #[must_use]
    pub const fn deflated(self, insets: SafeAreaInsets) -> Self {
        self.deflate(insets.left + insets.right, insets.top + insets.bottom)
    }

    /// Returns constraints with the width and height axes swapped,
    /// mirroring Flutter's `flipped()`.
    #[must_use]
    pub const fn flipped(self) -> Self {
        let this = self.normalize();
        Self::new(
            this.min_height,
            this.max_height,
            this.min_width,
            this.max_width,
        )
    }

    /// Returns constraints keeping only the width bounds, mirroring
    /// Flutter's `widthConstraints()`: height becomes `0.0..=∞`.
    #[must_use]
    pub const fn width_constraints(self) -> Self {
        let this = self.normalize();
        Self::new(this.min_width, this.max_width, 0.0, f32::INFINITY)
    }

    /// Returns constraints keeping only the height bounds, mirroring
    /// Flutter's `heightConstraints()`: width becomes `0.0..=∞`.
    #[must_use]
    pub const fn height_constraints(self) -> Self {
        let this = self.normalize();
        Self::new(0.0, f32::INFINITY, this.min_height, this.max_height)
    }

    /// Returns constraints tight on each given axis as close to the extent
    /// as possible while respecting these constraints, mirroring Flutter's
    /// `tighten({width, height})`. Omitted axes keep their interval.
    #[must_use]
    pub const fn tighten(self, width: Option<f32>, height: Option<f32>) -> Self {
        let this = self.normalize();
        let (min_width, max_width) = match width {
            Some(width) => {
                let clamped = clamp_extent(width, this.min_width, this.max_width);
                (clamped, clamped)
            }
            None => (this.min_width, this.max_width),
        };
        let (min_height, max_height) = match height {
            Some(height) => {
                let clamped = clamp_extent(height, this.min_height, this.max_height);
                (clamped, clamped)
            }
            None => (this.min_height, this.max_height),
        };
        Self {
            min_width,
            max_width,
            min_height,
            max_height,
        }
    }

    /// Returns the constraints closest to these that also satisfy
    /// `constraints`, mirroring Flutter's `enforce` (the `ConstrainedBox`
    /// semantics): every bound is clamped into the other interval.
    #[must_use]
    pub const fn enforce(self, constraints: Self) -> Self {
        let this = self.normalize();
        let other = constraints.normalize();
        Self::new(
            clamp_extent(this.min_width, other.min_width, other.max_width),
            clamp_extent(this.max_width, other.min_width, other.max_width),
            clamp_extent(this.min_height, other.min_height, other.max_height),
            clamp_extent(this.max_height, other.min_height, other.max_height),
        )
    }

    /// Returns the width closest to `width` that satisfies these
    /// constraints, mirroring Flutter's `constrainWidth`.
    #[must_use]
    pub const fn constrain_width(self, width: f32) -> f32 {
        let this = self.normalize();
        clamp_extent(width, this.min_width, this.max_width)
    }

    /// Returns the height closest to `height` that satisfies these
    /// constraints, mirroring Flutter's `constrainHeight`.
    #[must_use]
    pub const fn constrain_height(self, height: f32) -> f32 {
        let this = self.normalize();
        clamp_extent(height, this.min_height, this.max_height)
    }

    /// Returns the size closest to `(width, height)` that satisfies these
    /// constraints, mirroring Flutter's `constrain(Size)` (and
    /// `constrainDimensions`).
    #[must_use]
    pub const fn constrain_size(self, width: f32, height: f32) -> Vec2 {
        Vec2::new(self.constrain_width(width), self.constrain_height(height))
    }

    /// Alias of [`Self::constrain_size`] matching Flutter's
    /// `constrainDimensions(width, height)`.
    #[must_use]
    pub const fn constrain_dimensions(self, width: f32, height: f32) -> Vec2 {
        self.constrain_size(width, height)
    }

    /// Returns a size closest to `(width, height)` that satisfies these
    /// constraints while attempting to preserve the given size's aspect
    /// ratio, mirroring Flutter's
    /// `constrainSizeAndAttemptToPreserveAspectRatio(Size)`
    /// (`rendering/box.dart:317-361`).
    ///
    /// The iteration order is Flutter's, and the order is observable:
    /// tight constraints return [`Self::smallest`]; an empty size
    /// (`width <= 0.0 || height <= 0.0` after sanitizing, like
    /// [`Self::constrain_size`]) returns plain [`Self::constrain_size`].
    ///
    /// Otherwise the width is capped at `max_width`, then the height at
    /// `max_height`, then raised to `min_width`, then to `min_height` (each
    /// step recomputing the other axis from the ratio), and the result is
    /// finally clamped per axis — so conflicting minima can still break the
    /// ratio in the last step, exactly as in Flutter.
    ///
    /// Doubly-unbounded fallback: Flutter's helper itself never throws for
    /// unbounded maxima — with a finite size it simply constrains that size
    /// (the minima still apply).
    ///
    /// The both-axes-unbounded throw lives in the *caller*
    /// `RenderAspectRatio._applyAspectRatio`
    /// (`rendering/proxy_box.dart:525-534`), which has no given size to
    /// preserve.
    ///
    /// A future aspect-ratio runtime pass must debug-assert a bounded axis
    /// there before choosing a size, while `FittedBox`-style callers
    /// legitimately pass unbounded constraints with a natural child size and
    /// get that size back.
    #[must_use]
    pub const fn constrain_size_and_attempt_to_preserve_aspect_ratio(
        self,
        width: f32,
        height: f32,
    ) -> Vec2 {
        let this = self.normalize();
        if this.is_tight() {
            return this.smallest();
        }
        let mut width = sanitize_extent(width);
        let mut height = sanitize_extent(height);
        if width <= 0.0 || height <= 0.0 {
            return this.constrain_size(width, height);
        }
        let aspect_ratio = width / height;
        if width > this.max_width {
            width = this.max_width;
            height = width / aspect_ratio;
        }
        if height > this.max_height {
            height = this.max_height;
            width = height * aspect_ratio;
        }
        if width < this.min_width {
            width = this.min_width;
            height = width / aspect_ratio;
        }
        if height < this.min_height {
            height = this.min_height;
            width = height * aspect_ratio;
        }
        this.constrain_size(width, height)
    }

    /// Returns the biggest size satisfying these constraints, mirroring
    /// Flutter's `biggest` (either extent may stay infinite).
    #[must_use]
    pub const fn biggest(self) -> Vec2 {
        self.constrain_size(f32::INFINITY, f32::INFINITY)
    }

    /// Returns the smallest size satisfying these constraints, mirroring
    /// Flutter's `smallest`.
    #[must_use]
    pub const fn smallest(self) -> Vec2 {
        self.constrain_size(0.0, 0.0)
    }

    /// Returns whether exactly one width satisfies these constraints,
    /// mirroring Flutter's `hasTightWidth`.
    #[must_use]
    pub const fn has_tight_width(self) -> bool {
        self.min_width >= self.max_width
    }

    /// Returns whether exactly one height satisfies these constraints,
    /// mirroring Flutter's `hasTightHeight`.
    #[must_use]
    pub const fn has_tight_height(self) -> bool {
        self.min_height >= self.max_height
    }

    /// Returns whether exactly one size satisfies these constraints,
    /// mirroring Flutter's `isTight`.
    #[must_use]
    pub const fn is_tight(self) -> bool {
        self.has_tight_width() && self.has_tight_height()
    }

    /// Returns whether the width has an upper bound, mirroring Flutter's
    /// `hasBoundedWidth`.
    #[must_use]
    pub const fn has_bounded_width(self) -> bool {
        self.max_width.is_finite()
    }

    /// Returns whether the height has an upper bound, mirroring Flutter's
    /// `hasBoundedHeight`.
    #[must_use]
    pub const fn has_bounded_height(self) -> bool {
        self.max_height.is_finite()
    }

    /// Returns whether the width constraint is infinite (`min_width` is
    /// positive infinity, so the axis must later be enforced/tightened
    /// against a definite extent before it can size a node), mirroring
    /// Flutter's `hasInfiniteWidth` (`rendering/box.dart:410`).
    #[must_use]
    pub const fn has_infinite_width(self) -> bool {
        self.min_width >= f32::INFINITY
    }

    /// Returns whether the height constraint is infinite, mirroring
    /// Flutter's `hasInfiniteHeight` (`rendering/box.dart:425`).
    #[must_use]
    pub const fn has_infinite_height(self) -> bool {
        self.min_height >= f32::INFINITY
    }

    /// Returns whether `(width, height)` satisfies these (normalized)
    /// constraints, mirroring Flutter's `isSatisfiedBy(Size)`
    /// (`rendering/box.dart:428-434`). `NaN` extents satisfy nothing,
    /// because every comparison against them is false.
    #[must_use]
    pub const fn is_satisfied_by(self, width: f32, height: f32) -> bool {
        let this = self.normalize();
        this.min_width <= width
            && width <= this.max_width
            && this.min_height <= height
            && height <= this.max_height
    }

    /// Scales every bound by `factor`, mirroring Flutter's `operator *`
    /// (`rendering/box.dart:437-444`) on the normalized interval; the `*`
    /// impl delegates here. A factor producing `NaN`/negative products
    /// asserts in debug via [`Self::new`] and sanitizes in release.
    #[must_use]
    pub const fn scaled(self, factor: f32) -> Self {
        let this = self.normalize();
        Self::new(
            this.min_width * factor,
            this.max_width * factor,
            this.min_height * factor,
            this.max_height * factor,
        )
    }

    /// Scales every bound by the inverse of `factor`, mirroring Flutter's
    /// `operator /` (`rendering/box.dart:447-454`) on the normalized
    /// interval; the `/` impl delegates here.
    #[must_use]
    pub const fn divided_by(self, factor: f32) -> Self {
        let this = self.normalize();
        Self::new(
            this.min_width / factor,
            this.max_width / factor,
            this.min_height / factor,
            this.max_height / factor,
        )
    }

    /// Scales every bound by the inverse of `factor`, truncated toward
    /// zero to a whole number per bound, mirroring Dart's truncating-division
    /// operator `~/` (`rendering/box.dart:457-464`).
    ///
    /// Dart throws when the quotient is infinite/`NaN` (for example an
    /// unbounded maximum `~/ factor`); this crate instead keeps infinite
    /// quotients infinite (an unbounded axis stays unbounded) and lets `NaN`
    /// quotients assert in debug / sanitize in release via [`Self::new`],
    /// matching the crate's other sanitizers.
    #[must_use]
    pub const fn int_divide(self, factor: f32) -> Self {
        let this = self.normalize();
        Self::new(
            (this.min_width / factor).trunc(),
            (this.max_width / factor).trunc(),
            (this.min_height / factor).trunc(),
            (this.max_height / factor).trunc(),
        )
    }

    /// Computes the Euclidean remainder of every bound by `value`,
    /// mirroring Flutter's `operator %` (`rendering/box.dart:467-474`):
    /// the result lies in `0.0..|value|` regardless of signs (Dart's
    /// `%`), unlike Rust's truncating `%`, whose sign follows the
    /// dividend.
    ///
    /// Infinite bounds yield `NaN` remainders, which assert in debug /
    /// sanitize in release via [`Self::new`].
    #[must_use]
    pub const fn remainder(self, value: f32) -> Self {
        let this = self.normalize();
        Self::new(
            euclidean_remainder(this.min_width, value),
            euclidean_remainder(this.max_width, value),
            euclidean_remainder(this.min_height, value),
            euclidean_remainder(this.max_height, value),
        )
    }

    /// Writes these constraints into a [`UiStyle`], normalizing first so a
    /// struct-literal with `min > max` applies Flutter's `normalize`
    /// (the maximum rises to the minimum) instead of raw invalid extents.
    pub(super) const fn apply_to(self, style: &mut UiStyle) {
        let this = self.normalize();
        style.min_width = min_extent_val(this.min_width);
        style.max_width = max_extent_val(this.max_width);
        style.min_height = min_extent_val(this.min_height);
        style.max_height = max_extent_val(this.max_height);
    }
}

impl std::ops::Mul<f32> for BoxConstraints {
    type Output = Self;

    /// Scales every bound by `rhs`; see [`Self::scaled`].
    fn mul(self, rhs: f32) -> Self {
        self.scaled(rhs)
    }
}

impl std::ops::Div<f32> for BoxConstraints {
    type Output = Self;

    /// Scales every bound by the inverse of `rhs`; see
    /// [`Self::divided_by`].
    fn div(self, rhs: f32) -> Self {
        self.divided_by(rhs)
    }
}

impl std::ops::Rem<f32> for BoxConstraints {
    type Output = Self;

    /// Computes the Euclidean remainder of every bound by `rhs`; see
    /// [`Self::remainder`].
    fn rem(self, rhs: f32) -> Self {
        self.remainder(rhs)
    }
}
