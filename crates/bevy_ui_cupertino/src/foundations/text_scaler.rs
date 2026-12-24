//! Cupertino text scaling: the legacy builder enum and its conversion
//! onto the foundation [`TextScaler`](bevy_ui_foundation::TextScaler)
//! component.
//!
//! [`CupertinoTextScaler`] mirrors Flutter's `TextScaler`
//! (`painting/text_scaler.dart:20-45,62-134`) as a builder convenience
//! over [`CupertinoThemeData::text_scale`](super::theme::CupertinoThemeData::text_scale).
//! Hosts apply it with `with_text_scaler`, or resolve a factor for a base
//! scale with [`CupertinoTextScaler::resolve`].
//!
//! Sanitising delegates to the single foundation rule
//! ([`bevy_ui_foundation::sanitize_text_scale_factor`] /
//! [`bevy_ui_foundation::sanitize_text_scale_bounds`], federated by
//! `found-text-input` WP-1). Finite and `>= 0.0` passes through, including
//! `0.0`, which Flutter allows (`text_scaler.dart:79`); anything else
//! becomes `1.0`. Invalid clamp bounds collapse to the open `0.0..=∞`
//! range.
//!
//! There is deliberately no global `[0.5, 3.0]` window in the resolution
//! anymore (the deprecated legacy constants on `CupertinoThemeData` remain
//! readable only); Flutter knows only per-subtree clamps
//! (`text_scaler.dart:62-75`).
//!
//! For subtree (Dynamic Type) scaling, convert the builder enum onto the
//! foundation component with `TextScaler::from(...)` and attach it to an
//! ancestor. Under the foundation's replace-the-inherited nesting
//! (`text_scaler.dart:20-45`), `Linear` replaces the global factor,
//! `NoScaling` restores `1.0`, and `Clamped` narrows the inherited factor.
//! This is exactly the legacy [`CupertinoTextScaler::resolve`] semantics,
//! pinned by the equivalence-matrix test below.
//!
//! Runtime font syncs resolve a subtree factor through
//! `components::shared::resolved_theme_text_scale` (WP-2 core, rolled out
//! to every font sync by WP-3, with a driven foundation media-query scaler
//! as the inherited source above the theme factor, CUP-03).

/// Sanitises a raw text scale factor by delegating to the central
/// foundation rule ([`bevy_ui_foundation::sanitize_text_scale_factor`]).
///
/// Finite and `>= 0.0` passes through unchanged, including `0.0`, which
/// Flutter allows (`TextScaler.linear(0)`, `painting/text_scaler.dart:79`),
/// while non-finite or negative values fall back to `1.0` (unscaled).
/// There is deliberately no range clamp: Flutter knows no global scale
/// window (`painting/text_scaler.dart:62-75`), only per-subtree clamps.
pub(crate) const fn sanitize_text_scale(scale: f32) -> f32 {
    bevy_ui_foundation::sanitize_text_scale_factor(scale)
}

/// Sanitises a [`CupertinoTextScaler::Clamped`] `(min, max)` pair by
/// delegating to the central foundation rule
/// ([`bevy_ui_foundation::sanitize_text_scale_bounds`]).
///
/// A finite `0.0 <= min <= max` pair passes through; anything else (a
/// non-finite or negative minimum, an inverted range) collapses to the open
/// `0.0..=∞` range. Mirrors Flutter's `TextScaler.clamp` asserts
/// (`painting/text_scaler.dart:62-75`).
pub(crate) const fn sanitize_text_scale_bounds(min: f32, max: f32) -> (f32, f32) {
    bevy_ui_foundation::sanitize_text_scale_bounds(min, max)
}

/// The identity factor mapping: the inherited factor passes through
/// unchanged.
///
/// Used as the inner scaler of a converted [`CupertinoTextScaler::Clamped`],
/// so the clamp narrows the inherited factor (Flutter's
/// `ambientScaler.clamp(...)`, `text_scaler.dart:62-75`) instead of freezing
/// it. Under the foundation's replace semantics a `Linear(1.0)` inner would
/// resolve to the constant `1.0` (see the migration note in
/// `bevy_ui_foundation::display::text_scaler`); `clamped_max` uses the same
/// identity shape.
const fn identity_factor(factor: f32) -> f32 {
    factor
}

/// Text scaling strategy, mirroring Flutter's `TextScaler`
/// (`painting/text_scaler.dart:20-45,62-134`).
///
/// This is a builder convenience that maps onto the theme's plain
/// [`CupertinoThemeData::text_scale`](super::theme::CupertinoThemeData::text_scale)
/// `f32` field.
///
/// The field is kept for compatibility with hosts that read or assign it
/// directly; every effective read through
/// `CupertinoThemeData::effective_text_scale` re-sanitises it.
///
/// Apply it with
/// [`CupertinoThemeData::with_text_scaler`](super::theme::CupertinoThemeData::with_text_scaler),
/// resolve a factor for a subtree with [`Self::resolve`], or convert it onto
/// the foundation component for subtree scaling
/// (`bevy_ui_foundation::TextScaler::from(scaler)`).
#[derive(Debug, Clone, Copy)]
pub enum CupertinoTextScaler {
    /// Proportional scaling by the given factor, sanitised like
    /// [`CupertinoThemeData::with_text_scale`](super::theme::CupertinoThemeData::with_text_scale)
    /// (Flutter's `TextScaler.linear`, `painting/text_scaler.dart:23-24`).
    Linear(f32),
    /// Narrows the ambient (base) scale into `[min, max]`, like
    /// Flutter's `TextScaler.clamp`
    /// (`painting/text_scaler.dart:62-75`): the base scale is sanitised
    /// first, then clamped into the sanitised bounds.
    Clamped {
        /// Inclusive lower bound of the resolved scale factor.
        min: f32,
        /// Inclusive upper bound of the resolved scale factor.
        max: f32,
    },
    /// Font-size-dependent custom scaler.
    ///
    /// The plain function pointer maps the input font size to the scaled
    /// font size, mirroring Flutter's open `TextScaler.scale(fontSize)`
    /// subclass hook (`painting/text_scaler.dart:34-45`).
    ///
    /// Converted onto the foundation
    /// [`TextScaler::CustomScale`](bevy_ui_foundation::TextScaler::CustomScale)
    /// component, it scales each font size non-linearly.
    Custom(fn(f32) -> f32),
    /// No scaling: the resolved factor is always `1.0`, whatever the
    /// base scale is (Flutter's `TextScaler.noScaling`,
    /// `painting/text_scaler.dart:32`).
    NoScaling,
}

impl PartialEq for CupertinoTextScaler {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Linear(a), Self::Linear(b)) => {
                sanitize_text_scale(*a) == sanitize_text_scale(*b)
            }
            // Flutter's `noScaling` is literally `linear(1.0)`.
            (Self::Linear(factor), Self::NoScaling) | (Self::NoScaling, Self::Linear(factor)) => {
                sanitize_text_scale(*factor) == 1.0
            }
            (
                Self::Clamped {
                    min: min_a,
                    max: max_a,
                },
                Self::Clamped {
                    min: min_b,
                    max: max_b,
                },
            ) => {
                sanitize_text_scale_bounds(*min_a, *max_a)
                    == sanitize_text_scale_bounds(*min_b, *max_b)
            }
            // Capture-less function pointers compare by address.
            (Self::Custom(a), Self::Custom(b)) => std::ptr::fn_addr_eq(*a, *b),
            (Self::NoScaling, Self::NoScaling) => true,
            _ => false,
        }
    }
}

impl CupertinoTextScaler {
    /// Creates a font-size-dependent custom scaler (see [`Self::Custom`]).
    #[must_use]
    pub const fn custom(scale: fn(f32) -> f32) -> Self {
        Self::Custom(scale)
    }

    /// Resolves this scaler to a concrete scale factor for `base_scale`.
    ///
    /// [`Self::Linear`] ignores the base, and [`Self::NoScaling`] ignores it
    /// too. [`Self::Clamped`] sanitises the base and then clamps it into its
    /// sanitised bounds. [`Self::Custom`] is font-size dependent; this
    /// factor form evaluates it at unit font size (`scale(1.0)`), while
    /// [`Self::scale`] evaluates the real size.
    ///
    /// Sanitising is the foundation rule (finite and `>= 0.0`, else `1.0`,
    /// with no global range clamp since Flutter has none,
    /// `painting/text_scaler.dart:62-75`).
    #[must_use]
    pub fn resolve(self, base_scale: f32) -> f32 {
        match self {
            Self::Linear(factor) => sanitize_text_scale(factor),
            Self::Clamped { min, max } => {
                let (min, max) = sanitize_text_scale_bounds(min, max);
                sanitize_text_scale(base_scale).clamp(min, max)
            }
            Self::Custom(scale) => sanitize_text_scale(scale(1.0)),
            Self::NoScaling => 1.0,
        }
    }

    /// Scales `font_size` by this scaler resolved against `base_scale`.
    ///
    /// Mirrors Flutter's `TextScaler.scale(fontSize)`
    /// (`painting/text_scaler.dart:41-45`): a non-finite or negative
    /// `font_size` resolves to `0.0` instead of propagating into a
    /// `FontSize`.
    ///
    /// A [`Self::Custom`] callback receives the sanitised font size directly
    /// and ignores `base_scale` (Flutter's replacing custom subclass), with a
    /// non-finite or negative callback output falling back to the input size.
    #[must_use]
    pub fn scale(self, font_size: f32, base_scale: f32) -> f32 {
        if !font_size.is_finite() || font_size < 0.0 {
            return 0.0;
        }
        match self {
            Self::Custom(scale) => {
                let scaled = scale(font_size);
                if scaled.is_finite() && scaled >= 0.0 {
                    scaled
                } else {
                    font_size
                }
            }
            other => (font_size * other.resolve(base_scale)).max(0.0),
        }
    }
}

/// Converts the legacy builder enum onto the foundation subtree
/// scaler component.
///
/// The mapping preserves [`CupertinoTextScaler::resolve`] semantics
/// against any inherited factor (pinned by the equivalence-matrix
/// test): `Linear(f)` replaces the inherited factor with the sanitised
/// `f`, and `NoScaling` restores `1.0` - Flutter's
/// replace-the-`MediaQuery` nesting (`text_scaler.dart:20-45`).
/// `Clamped { min, max }` narrows the inherited factor into the
/// sanitised bounds.
///
/// The clamp wraps the identity mapping rather than a `Linear(1.0)` inner:
/// under the foundation's replace semantics `Linear(1.0)` would freeze the
/// factor at `1.0` clamped, whereas Flutter's `clamp` passes the ambient
/// scaler through and only narrows its result
/// (`text_scaler.dart:62-75,127-131`). This is the same identity shape as
/// the foundation's own `clamped_max`.
///
/// `Custom` becomes [`bevy_ui_foundation::TextScaler::CustomScale`],
/// passing the font-size-dependent hook through unchanged.
impl From<CupertinoTextScaler> for bevy_ui_foundation::TextScaler {
    fn from(scaler: CupertinoTextScaler) -> Self {
        match scaler {
            CupertinoTextScaler::Linear(factor) => Self::linear(factor),
            CupertinoTextScaler::Clamped { min, max } => {
                Self::clamped(min, max, Self::custom(identity_factor))
            }
            CupertinoTextScaler::Custom(scale) => Self::custom_scale(scale),
            CupertinoTextScaler::NoScaling => Self::no_scaling(),
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy_ui_foundation::TextScaler;

    use super::{
        CupertinoTextScaler, identity_factor, sanitize_text_scale, sanitize_text_scale_bounds,
    };

    #[test]
    fn sanitize_delegates_to_the_foundation_rule() {
        // Flutter `painting/text_scaler.dart:79` asserts only
        // `factor >= 0`: `linear(0)` is legal and scales to zero;
        // `5.0` (large Dynamic Type) passes unclamped; non-finite or
        // negative input degrades to the neutral `1.0`.
        let cases: [(f32, f32); 9] = [
            (0.0, 0.0),
            (5.0, 5.0),
            (0.1, 0.1),
            (1.5, 1.5),
            (-1.0, 1.0),
            (-2.0, 1.0),
            (f32::NAN, 1.0),
            (f32::INFINITY, 1.0),
            (f32::NEG_INFINITY, 1.0),
        ];
        for (input, expected) in cases {
            assert_eq!(
                sanitize_text_scale(input).to_bits(),
                expected.to_bits(),
                "sanitize_text_scale({input}) must be {expected}"
            );
        }
        // Bounds (`text_scaler.dart:62-66` asserts): a finite
        // `0.0 <= min <= max` pair passes through; anything else
        // (inverted, non-finite or negative minimum) opens to
        // `0.0..=∞`.
        assert_eq!(sanitize_text_scale_bounds(0.5, 1.5), (0.5, 1.5));
        assert_eq!(sanitize_text_scale_bounds(1.0, 1.235), (1.0, 1.235));
        assert_eq!(
            sanitize_text_scale_bounds(0.0, f32::INFINITY),
            (0.0, f32::INFINITY)
        );
        assert_eq!(sanitize_text_scale_bounds(2.0, 1.0), (0.0, f32::INFINITY));
        assert_eq!(
            sanitize_text_scale_bounds(f32::NAN, 1.0),
            (0.0, f32::INFINITY)
        );
        assert_eq!(sanitize_text_scale_bounds(-1.0, 1.0), (0.0, f32::INFINITY));
    }

    #[test]
    fn text_scaler_enum_resolves_like_flutter_text_scaler() {
        // Flutter `painting/text_scaler.dart`: `TextScaler.linear(f)`
        // (`:23-24`), `TextScaler.noScaling` (`:32`), and
        // `TextScaler.clamp(minScaleFactor:, maxScaleFactor:)`
        // (`:62-75`, asserts finite non-negative minimum and a maximum
        // not below it).
        assert_eq!(CupertinoTextScaler::Linear(2.0).resolve(1.0), 2.0);
        assert_eq!(CupertinoTextScaler::Linear(f32::NAN).resolve(1.0), 1.0);
        // `linear(0)` is legal in Flutter (`text_scaler.dart:79`) and
        // resolves to 0.0; out-of-window finite factors are not
        // clamped either (no global window in Flutter).
        assert_eq!(CupertinoTextScaler::Linear(0.0).resolve(1.0), 0.0);
        assert_eq!(CupertinoTextScaler::Linear(5.0).resolve(1.0), 5.0);
        assert_eq!(CupertinoTextScaler::Linear(0.1).resolve(1.0), 0.1);

        assert_eq!(CupertinoTextScaler::NoScaling.resolve(2.5), 1.0);
        assert_eq!(CupertinoTextScaler::NoScaling.resolve(f32::NAN), 1.0);
        assert_eq!(CupertinoTextScaler::NoScaling.scale(17.0, 2.5), 17.0);

        let clamped = CupertinoTextScaler::Clamped { min: 0.5, max: 1.5 };
        assert_eq!(clamped.resolve(2.0), 1.5);
        assert_eq!(clamped.resolve(1.25), 1.25);
        assert_eq!(clamped.resolve(0.1), 0.5);
        assert_eq!(clamped.resolve(f32::NAN), 1.0);
        assert_eq!(clamped.scale(10.0, 2.0), 15.0);

        // Invalid bounds (inverted, non-finite, negative minimum) fall
        // back to the open foundation range instead of panicking in
        // clamp, so the (sanitised) base passes through unchanged.
        let inverted = CupertinoTextScaler::Clamped { min: 2.0, max: 1.0 };
        assert_eq!(inverted.resolve(2.0), 2.0);
        assert_eq!(inverted.resolve(9.0), 9.0);
        let nan_bounds = CupertinoTextScaler::Clamped {
            min: f32::NAN,
            max: 1.0,
        };
        assert_eq!(nan_bounds.resolve(2.0), 2.0);

        // Explicit bounds are honoured as authored — no intersection
        // with a global window that Flutter does not have.
        let wide = CupertinoTextScaler::Clamped {
            min: 0.0,
            max: 10.0,
        };
        assert_eq!(wide.resolve(9.0), 9.0);
        assert_eq!(wide.resolve(0.05), 0.05);
        assert_eq!(wide.resolve(20.0), 10.0);
    }

    #[test]
    fn no_scaling_equals_linear_one_like_flutter() {
        assert_eq!(
            CupertinoTextScaler::NoScaling,
            CupertinoTextScaler::Linear(1.0)
        );
        assert_eq!(
            CupertinoTextScaler::Linear(1.0),
            CupertinoTextScaler::NoScaling
        );
        assert_ne!(
            CupertinoTextScaler::NoScaling,
            CupertinoTextScaler::Linear(0.5)
        );
        assert_eq!(
            CupertinoTextScaler::NoScaling.resolve(3.0).to_bits(),
            CupertinoTextScaler::Linear(1.0).resolve(3.0).to_bits()
        );
    }

    #[test]
    fn text_scaler_partial_eq_canonicalizes_like_resolution() {
        // NaN sanitizes to 1.0, so Linear(NaN) compares equal to itself
        // and to NoScaling/Linear(1.0), matching resolve().
        assert_eq!(
            CupertinoTextScaler::Linear(f32::NAN),
            CupertinoTextScaler::Linear(f32::NAN)
        );
        assert_eq!(
            CupertinoTextScaler::Linear(f32::NAN),
            CupertinoTextScaler::NoScaling
        );

        // Clamped bounds that sanitize to the same open range compare equal.
        let inverted = CupertinoTextScaler::Clamped { min: 2.0, max: 1.0 };
        let open = CupertinoTextScaler::Clamped {
            min: 0.0,
            max: f32::INFINITY,
        };
        assert_eq!(inverted, open);

        // Bounds with a non-finite minimum also collapse to the open range.
        let nan_min = CupertinoTextScaler::Clamped {
            min: f32::NAN,
            max: 1.0,
        };
        assert_eq!(nan_min, open);
    }

    #[test]
    fn custom_scaler_maps_font_size_and_converts_to_custom_scale() {
        // CUP-F08: the Cupertino enum's Custom variant mirrors
        // Flutter's `TextScaler.scale(fontSize)` hook
        // (`text_scaler.dart:34-45`) and passes through to the
        // foundation `CustomScale` variant.
        fn degressive(size: f32) -> f32 {
            if size <= 16.0 {
                size * 1.5
            } else {
                (size - 16.0).mul_add(1.2, 24.0)
            }
        }

        let scaler = CupertinoTextScaler::Custom(degressive);
        assert_eq!(scaler.scale(10.0, 3.0), 15.0);
        assert_eq!(scaler.scale(26.0, 3.0), 36.0);
        assert_eq!(scaler.scale(f32::NAN, 1.0), 0.0);
        assert_eq!(scaler.resolve(1.0), 1.5);
        assert_eq!(scaler, CupertinoTextScaler::custom(degressive));
        let converted = TextScaler::from(scaler);
        assert_eq!(converted, TextScaler::CustomScale(degressive));
        for size in [0.0_f32, 10.0, 16.0, 26.0, 48.0] {
            for base in [0.0_f32, 1.0, 2.5, f32::NAN] {
                assert_eq!(
                    converted.scale_font_size(size, base).to_bits(),
                    scaler.scale(size, base).to_bits(),
                    "custom scaler conversion must agree at {size}pt base {base}"
                );
            }
        }
    }

    #[test]
    fn from_conversion_preserves_legacy_resolve_semantics() {
        // Equivalence matrix: the converted foundation scaler must
        // resolve against every inherited factor exactly like the
        // legacy builder resolved against its base scale (Flutter
        // `text_scaler.dart:62-75,127-131` for the clamp shape).
        // In particular the converted `Clamped` narrows the inherited
        // factor — it must not freeze at `1.0` clamped, which a
        // `Linear(1.0)` inner would do under the foundation's replace
        // semantics.
        let scalers = [
            CupertinoTextScaler::Linear(0.0),
            CupertinoTextScaler::Linear(0.1),
            CupertinoTextScaler::Linear(2.0),
            CupertinoTextScaler::Linear(5.0),
            CupertinoTextScaler::Linear(-1.0),
            CupertinoTextScaler::Linear(f32::NAN),
            CupertinoTextScaler::NoScaling,
            CupertinoTextScaler::Clamped { min: 0.5, max: 1.5 },
            CupertinoTextScaler::Clamped {
                min: 1.0,
                max: 1.235,
            },
            CupertinoTextScaler::Clamped { min: 2.0, max: 1.0 },
            CupertinoTextScaler::Clamped {
                min: f32::NAN,
                max: 1.0,
            },
            CupertinoTextScaler::Clamped {
                min: 0.0,
                max: f32::INFINITY,
            },
        ];
        let bases = [
            0.0,
            0.1,
            0.5,
            1.0,
            1.25,
            1.5,
            2.0,
            5.0,
            -2.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        for scaler in scalers {
            let converted = TextScaler::from(scaler);
            for base in bases {
                assert_eq!(
                    converted.resolve_factor(base).to_bits(),
                    scaler.resolve(base).to_bits(),
                    "{scaler:?} converted must resolve like legacy at base {base}"
                );
            }
        }
    }

    #[test]
    fn from_conversion_shapes_match_the_foundation_variants() {
        // Structural mapping: Linear/NoScaling keep their variant;
        // Clamped carries the sanitised bounds and an identity inner
        // (the `clamped_max` pass-through shape), with corrupt bounds
        // opened to `0.0..=∞` like every foundation clamp.
        assert_eq!(
            TextScaler::from(CupertinoTextScaler::Linear(2.0)),
            TextScaler::Linear(2.0)
        );
        // Construction sanitises: a corrupt linear factor stores 1.0.
        assert_eq!(
            TextScaler::from(CupertinoTextScaler::Linear(f32::NAN)),
            TextScaler::Linear(1.0)
        );
        assert_eq!(
            TextScaler::from(CupertinoTextScaler::NoScaling),
            TextScaler::NoScaling
        );
        // Non-Clamped results collapse to a NaN sentinel triple so the
        // assertions below fail with the mismatched values.
        let clamped_bounds = |scaler: TextScaler| match scaler {
            TextScaler::Clamped { min, max, inner } => {
                (min, max, *inner == TextScaler::custom(identity_factor))
            }
            _ => (f32::NAN, f32::NAN, false),
        };
        assert_eq!(
            clamped_bounds(TextScaler::from(CupertinoTextScaler::Clamped {
                min: 0.5,
                max: 1.5
            })),
            (0.5, 1.5, true)
        );
        assert_eq!(
            clamped_bounds(TextScaler::from(CupertinoTextScaler::Clamped {
                min: 2.0,
                max: 1.0
            })),
            (0.0, f32::INFINITY, true)
        );
    }
}
