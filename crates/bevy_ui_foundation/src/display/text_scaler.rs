//! Subtree text scaling, equivalent to Flutter's `TextScaler`.
//!
//! Flutter carries the scaler in `MediaQuery`
//! (`widgets/media_query.dart` › `textScaler`, `text_scaler.dart`):
//! `TextScaler.noScaling` (`text_scaler.dart:32`) keeps descendants at
//! their base size, `TextScaler.linear(f)` multiplies by `f`, and
//! `TextScaler.clamp(minScaleFactor, maxScaleFactor)` (constructed via
//! `MediaQuery.withClampedTextScaling`, used by `NavigationBar` labels
//! at `1.3` in `material/navigation_bar.dart:31` and `AppBar` titles at
//! `1.34` in `material/app_bar.dart:44`) clamps the inherited factor.
//!
//! In Bevy there is no widget-tree `MediaQuery`, so the scaler is a
//! component attachable to any ancestor (or to the text node itself).
//! Resolution *replaces* the inherited factor (usually the design
//! system's global text scale), matching Flutter's replace-the-
//! `MediaQuery` nesting: `Linear(f)` resolves to `f` and `NoScaling`
//! to `1.0` (literal `TextScaler.linear(1.0)` equality,
//! `text_scaler.dart:32`), whatever `inherited` is; `Clamped` clamps the
//! inner resolution into its bounds; `Custom(f)` maps the inherited
//! factor through the plain function pointer `f` (the compatibility
//! factor hook); and `CustomScale(f)` maps the *font size* through `f`
//! (Flutter's open `scale(fontSize)` subclass hook,
//! `text_scaler.dart:34-45`). Only the nearest scaler at or above a
//! text node applies, so a subtree scaler wins over every farther
//! ancestor and over the global fallback. [`TextScaler::clamp`] applies
//! Flutter's clamp identity/intersection rules (`text_scaler.dart:62-75`
//! and `:92-100`).
//!
//! Consumers: the Md3 typography sync and the `UiText` scaler sync
//! (`text_scaler_sync`) resolve the nearest scaler against the
//! global factor of the foundation media query
//! (`MediaQueryData.text_scaler`, `media_query.dart:222` — WP-7;
//! the Md3 theme factor is only the typography fallback while no
//! media-query resource exists, and the Md3 projection sync mirrors
//! it into the media query while no host value is driven there).
//! The `UiText` sync applies the result live to every
//! `UiText`-spawned root/span; `UiText::text_scaler(...)` inserts
//! this component at spawn (its legacy `text_scale(f32)` builder
//! inserts a widget-local `Linear` scaler the same way when the
//! factor is not `1.0`), and hosts may attach the component to any
//! ancestor directly.
//!
//! Migration from the former multiplicative semantics: a
//! `Clamped { inner: Linear(1.0) }` no longer passes the inherited
//! factor through — `Linear` now replaces it, so it resolves to the
//! constant `1.0` clamped into the bounds. [`TextScaler::clamped_max`]
//! (the `NavigationBar`/`AppBar` subtree shape) keeps its
//! pass-the-ambient-through behaviour by wrapping the identity
//! [`TextScaler::Custom`] function instead.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Query;

/// Maximum ancestors [`nearest_text_scaler`] walks (malformed guard).
pub const MAX_TEXT_SCALER_DEPTH: usize = 64;

/// How a subtree's font sizes scale, mirroring Flutter's `TextScaler`
/// (`text_scaler.dart`).
///
/// Factors are sanitised at construction: non-finite or negative
/// values collapse to `1.0` (linear) so a corrupt platform report
/// cannot explode or invert text sizes. Direct enum-variant literals
/// bypass the constructors; [`Self::resolve_factor`] sanitises again
/// on every read. [`sanitize_text_scale_factor`] is the one central
/// rule (finite and `>= 0.0`, else `1.0`, no range clamp) that the
/// design-system themes delegate to — Flutter knows no global scale
/// window, only an optional per-subtree clamp (`text_scaler.dart:62-75`).
#[derive(Debug, Clone, Component)]
pub enum TextScaler {
    /// Scales by exactly `f`, replacing the inherited factor
    /// (`TextScaler.linear`, `text_scaler.dart:26`).
    Linear(f32),
    /// Clamps the inner factor into `min..=max`
    /// (`TextScaler.clamp` via `withClampedTextScaling`,
    /// `text_scaler.dart:62-75`).
    Clamped {
        /// Lower factor bound (inclusive).
        min: f32,
        /// Upper factor bound (inclusive).
        max: f32,
        /// Wrapped scaler whose resolution is clamped.
        inner: Box<Self>,
    },
    /// Custom factor mapping: the plain function pointer maps the
    /// (sanitised) inherited factor to the effective factor.
    ///
    /// Retained as the compatibility factor hook (for example the
    /// identity inner of a pass-through clamp or a host scaling a
    /// scope factor). Flutter's font-size-dependent subclass hook is
    /// [`Self::CustomScale`] (`scale(fontSize)`, `text_scaler.dart:34-45`);
    /// the result here is sanitised like every other factor.
    Custom(fn(f32) -> f32),
    /// Font-size-dependent custom scaler: the plain function pointer
    /// maps the (sanitised, non-negative) font size to the scaled font
    /// size, mirroring Flutter's open `TextScaler.scale(fontSize)`
    /// subclass hook (`text_scaler.dart:34-45`) while staying a
    /// capture-less function pointer. The result is sanitised: a
    /// non-finite or negative output falls back to the input font size
    /// (identity) so a corrupt callback cannot poison layout.
    CustomScale(fn(f32) -> f32),
    /// No scaling at all: the factor is always `1.0`
    /// (`TextScaler.noScaling`, `text_scaler.dart:32`). Flutter's
    /// `noScaling` is literally `TextScaler.linear(1.0)`, so this
    /// variant compares equal to [`Self::Linear`] at `1.0`.
    NoScaling,
}

impl PartialEq for TextScaler {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Linear(a), Self::Linear(b)) => a == b,
            // Flutter `TextScaler.noScaling` is `_LinearTextScaler(1.0)`
            // (`text_scaler.dart:32`), so the two shapes are equal.
            (Self::Linear(factor), Self::NoScaling) | (Self::NoScaling, Self::Linear(factor)) => {
                *factor == 1.0
            }
            (Self::NoScaling, Self::NoScaling) => true,
            (
                Self::Clamped {
                    min: min_a,
                    max: max_a,
                    inner: inner_a,
                },
                Self::Clamped {
                    min: min_b,
                    max: max_b,
                    inner: inner_b,
                },
            ) => min_a == min_b && max_a == max_b && inner_a == inner_b,
            // Capture-less function pointers compare by address; the
            // derived comparison is meaningless (and linted) for them.
            (Self::Custom(a), Self::Custom(b)) | (Self::CustomScale(a), Self::CustomScale(b)) => {
                std::ptr::fn_addr_eq(*a, *b)
            }
            _ => false,
        }
    }
}

impl Default for TextScaler {
    /// The identity scaler (`Linear(1.0)`).
    fn default() -> Self {
        Self::Linear(1.0)
    }
}

impl TextScaler {
    /// Creates a linear scaler replacing the inherited factor with
    /// `factor` (sanitised via [`sanitize_text_scale_factor`]: finite
    /// and `>= 0.0`, otherwise `1.0`; `0.0` is a legal factor and
    /// scales text to zero, `text_scaler.dart:79`).
    #[must_use]
    pub const fn linear(factor: f32) -> Self {
        Self::Linear(sanitize_text_scale_factor(factor))
    }

    /// Creates a custom factor scaler mapping the inherited factor
    /// through `scale` (see [`Self::Custom`]); the mapped result is
    /// sanitised on every read.
    #[must_use]
    pub const fn custom(scale: fn(f32) -> f32) -> Self {
        Self::Custom(scale)
    }

    /// Creates a font-size-dependent custom scaler mapping the input
    /// font size through `scale` (see [`Self::CustomScale`]): Flutter's
    /// open `TextScaler.scale(fontSize)` hook (`text_scaler.dart:34-45`).
    #[must_use]
    pub const fn custom_scale(scale: fn(f32) -> f32) -> Self {
        Self::CustomScale(scale)
    }

    /// Creates the no-scaling scaler (`TextScaler.noScaling`,
    /// `text_scaler.dart:32`); it compares equal to [`Self::linear`]
    /// at `1.0`.
    #[must_use]
    pub const fn no_scaling() -> Self {
        Self::NoScaling
    }

    /// Creates a clamped scaler wrapping `inner` between `min` and
    /// `max` (bounds sanitised; an inverted or non-finite range
    /// collapses to `0.0..=∞`).
    ///
    /// Follows Flutter's constructor simplifications
    /// (`text_scaler.dart:62-75,92-100`): equal bounds collapse to
    /// [`Self::linear`] at `min`, and a linear/identity inner folds into
    /// a clamped [`Self::linear`] factor. Use [`Self::clamp`] for the
    /// full clamp operation including nested-clamp intersection.
    #[must_use]
    pub fn clamped(min: f32, max: f32, inner: Self) -> Self {
        let (min, max) = sanitize_text_scale_bounds(min, max);
        if min >= max {
            return Self::linear(min);
        }
        match inner {
            Self::Linear(factor) => {
                Self::linear(sanitize_text_scale_factor(factor).clamp(min, max))
            }
            Self::NoScaling => Self::linear(1.0_f32.clamp(min, max)),
            other => Self::Clamped {
                min,
                max,
                inner: Box::new(other),
            },
        }
    }

    /// Creates a scaler clamping the inherited factor to at most `max`
    /// (the `NavigationBar` label / `AppBar` title shape): the ambient
    /// factor passes through the identity [`Self::Custom`] function
    /// and is then clamped, exactly like Flutter's
    /// `ambientScaler.clamp(maxScaleFactor: max)`
    /// (`text_scaler.dart:62-75`). A non-finite or negative `max`
    /// collapses to unbounded, like [`Self::clamped`].
    #[must_use]
    pub fn clamped_max(max: f32) -> Self {
        Self::clamped(0.0, max, Self::Custom(identity_factor))
    }

    /// Returns a sanitised copy, rebuilding `Clamped` bounds
    /// through the constructors so a direct variant literal cannot
    /// smuggle non-finite factors past readers. `Custom` and
    /// `CustomScale` function pointers pass through (their *results*
    /// are sanitised on every read).
    #[must_use]
    pub fn sanitized(&self) -> Self {
        match self {
            Self::Linear(factor) => Self::linear(*factor),
            Self::Clamped { min, max, inner } => Self::clamped(*min, *max, inner.sanitized()),
            Self::Custom(scale) => Self::custom(*scale),
            Self::CustomScale(scale) => Self::custom_scale(*scale),
            Self::NoScaling => Self::NoScaling,
        }
    }

    /// Restricts this scaler to `min..=max` per font size, mirroring
    /// Flutter's `TextScaler.clamp` (`text_scaler.dart:62-75,92-100`).
    ///
    /// Bounds are sanitised like [`Self::clamped`] (invalid ranges open
    /// to `0.0..=∞`). The Flutter simplification rules apply: the open
    /// range returns `self`; equal bounds collapse to a constant
    /// [`Self::linear`] at `min`; a linear/identity scaler narrows its
    /// factor and stays linear; clamping an already-clamped scaler
    /// intersects the two ranges, and disjoint or touching ranges
    /// collapse to `Linear(inner_min.clamp(min, max))` exactly like
    /// `_ClampedTextScaler.clamp`. Factor-custom and font-size-custom
    /// scalers wrap in a new [`Self::Clamped`] range.
    #[must_use]
    pub fn clamp(&self, min: f32, max: f32) -> Self {
        let (min, max) = sanitize_text_scale_bounds(min, max);
        if min <= 0.0 && max.is_infinite() && max.is_sign_positive() {
            return self.clone();
        }
        if min >= max {
            return Self::linear(min);
        }
        match self {
            Self::Linear(factor) => {
                let factor = sanitize_text_scale_factor(*factor);
                Self::linear(factor.clamp(min, max))
            }
            Self::NoScaling => {
                let clamped = 1.0_f32.clamp(min, max);
                if clamped.to_bits() == 1.0_f32.to_bits() {
                    Self::NoScaling
                } else {
                    Self::linear(clamped)
                }
            }
            Self::Clamped {
                min: old_min,
                max: old_max,
                inner,
            } => {
                let (old_min, old_max) = sanitize_text_scale_bounds(*old_min, *old_max);
                let new_min = old_min.max(min);
                let new_max = old_max.min(max);
                if new_max <= new_min {
                    Self::linear(old_min.clamp(min, max))
                } else {
                    Self::Clamped {
                        min: new_min,
                        max: new_max,
                        inner: inner.clone(),
                    }
                }
            }
            Self::Custom(_) | Self::CustomScale(_) => Self::Clamped {
                min,
                max,
                inner: Box::new(self.clone()),
            },
        }
    }

    /// Resolves the effective factor for `inherited` (the design
    /// system's global scale, usually `1.0` outside one), following
    /// Flutter's replace nesting (`text_scaler.dart:20-45,117-131`):
    /// `Linear` and `NoScaling` ignore `inherited` entirely, `Custom`
    /// maps it through its function, `CustomScale` evaluates its
    /// font-size function at unit size, and `Clamped` clamps the inner
    /// resolution into its (sanitised) bounds. Every result is
    /// sanitised to a finite, non-negative factor.
    #[must_use]
    pub fn resolve_factor(&self, inherited: f32) -> f32 {
        sanitize_text_scale_factor(self.scale_font_size(1.0, inherited))
    }

    /// Scales `font_size` against `inherited`, mirroring Flutter's
    /// `TextScaler.scale(fontSize)` (`text_scaler.dart:34-45`).
    ///
    /// `Linear` and `NoScaling` replace the inherited factor;
    /// `Custom` maps it; `CustomScale` maps the *font size* directly
    /// (ignoring `inherited`, like Flutter's replacing subclass hook);
    /// `Clamped` clamps the inner scaled size to
    /// `[min * font_size, max * font_size]` (the per-size clamp of
    /// `_ClampedTextScaler.scale`, `text_scaler.dart:127-131`).
    /// `font_size` is sanitised (finite and `>= 0.0`, else `0.0`); a
    /// custom-scale callback output that is non-finite or negative
    /// falls back to the input font size.
    #[must_use]
    pub fn scale_font_size(&self, font_size: f32, inherited: f32) -> f32 {
        let font_size = sanitize_font_size(font_size);
        let inherited = sanitize_text_scale_factor(inherited);
        match self {
            Self::Linear(factor) => font_size * sanitize_text_scale_factor(*factor),
            Self::Clamped { min, max, inner } => {
                let (min, max) = sanitize_text_scale_bounds(*min, *max);
                let scaled = inner.scale_font_size(font_size, inherited);
                let lower = min * font_size;
                let upper = if max.is_finite() {
                    max * font_size
                } else {
                    f32::INFINITY
                };
                scaled.clamp(lower, upper)
            }
            Self::Custom(scale) => font_size * sanitize_text_scale_factor(scale(inherited)),
            Self::CustomScale(scale) => sanitize_scaled_font_size(scale(font_size), font_size),
            Self::NoScaling => font_size,
        }
    }

    /// Scales `font_size` with the standalone factor (inherited `1.0`),
    /// mirroring Flutter's `TextScaler.scale(fontSize)`.
    #[must_use]
    pub fn scale(&self, font_size: f32) -> f32 {
        self.scale_font_size(font_size, 1.0)
    }

    /// Scales `font_size` against an inherited global factor.
    ///
    /// Under the replace semantics only `Custom` (and a `Clamped`
    /// wrapping a pass-through inner such as [`Self::clamped_max`])
    /// actually consult `inherited`; `Linear`/`NoScaling`/`CustomScale`
    /// replace it.
    #[must_use]
    pub fn scale_with(&self, font_size: f32, inherited: f32) -> f32 {
        self.scale_font_size(font_size, inherited)
    }
}

/// Sanitises a font size for scaling: finite and `>= 0.0` passes,
/// anything else becomes `0.0` (mirroring the sync's base-size rule).
const fn sanitize_font_size(font_size: f32) -> f32 {
    if font_size.is_finite() && font_size >= 0.0 {
        font_size
    } else {
        0.0
    }
}

/// Sanitises a font-size custom scaler's output: finite and `>= 0.0`
/// passes through, anything else falls back to `font_size` (identity)
/// so a corrupt callback cannot produce negative or `NaN` text sizes.
const fn sanitize_scaled_font_size(scaled: f32, font_size: f32) -> f32 {
    if scaled.is_finite() && scaled >= 0.0 {
        scaled
    } else {
        font_size
    }
}

/// The identity factor mapping: the inherited factor passes through
/// unchanged (the inner of [`TextScaler::clamped_max`]).
const fn identity_factor(factor: f32) -> f32 {
    factor
}

/// The central text-scale sanitising rule (no range clamp).
///
/// A finite, non-negative factor passes through unchanged
/// (including `0.0`, which Flutter allows — `TextScaler.linear(0)`,
/// `text_scaler.dart:79`); anything else (non-finite or negative)
/// collapses to the neutral `1.0`. There is deliberately **no**
/// global window: Flutter knows only optional per-subtree clamps
/// (`text_scaler.dart:62-75`, the `NavigationBar` `1.3` / `AppBar`
/// `1.34` shapes), and design-system themes delegate here instead
/// of keeping private copies of the rule.
#[must_use]
pub const fn sanitize_text_scale_factor(factor: f32) -> f32 {
    if factor.is_finite() && factor >= 0.0 {
        factor
    } else {
        1.0
    }
}

/// Sanitises a `(min, max)` clamp pair for [`TextScaler::Clamped`].
///
/// A finite `0.0 <= min <= max` pair passes through (`max` may be
/// `+∞`); anything else (non-finite or negative minimum, inverted
/// range) collapses to the open `0.0..=∞` range. Mirrors the asserts
/// of Flutter's `TextScaler.clamp` (`text_scaler.dart:62-75`).
#[must_use]
pub const fn sanitize_text_scale_bounds(min: f32, max: f32) -> (f32, f32) {
    if min.is_finite() && min >= 0.0 && max >= min {
        (min, max)
    } else {
        (0.0, f32::INFINITY)
    }
}

/// Composes a global factor, an optional subtree [`TextScaler`], and an
/// optional outer clamp into one effective factor (WP-7/F10).
///
/// The order mirrors Flutter's `MediaQuery.withClampedTextScaling`
/// (`text_scaler.dart:62-134` wrapping the ambient scaler): the
/// foundation scaler resolves first against `global`
/// (`Linear`/`NoScaling` replace it, `Custom`/`Clamped` map it), and
/// the design-system clamp (`clamp`, already sanitised by the caller —
/// a disabled Md3 `noScaling` clamp is passed as `(1.0, 1.0)`) wraps
/// the result. Without either, the sanitised global passes through.
/// This is the one composition the Md3 typography sync uses, so a
/// `ThemeTextScaleClamp` ancestor (`NavigationBar` `1.3`, `AppBar` `1.34`)
/// caps the factor even when a nearer foundation scaler is present —
/// previously the scaler suppressed the clamp entirely.
#[must_use]
pub fn compose_text_scale(
    global: f32,
    scaler: Option<&TextScaler>,
    clamp: Option<(f32, f32)>,
) -> f32 {
    let global = sanitize_text_scale_factor(global);
    let base = scaler.map_or(global, |scaler| scaler.resolve_factor(global));
    clamp.map_or(base, |(min, max)| {
        let (min, max) = sanitize_text_scale_bounds(min, max);
        base.clamp(min, max)
    })
}

/// Finds the nearest [`TextScaler`] at or above `entity`.
///
/// The walk starts at the entity itself and follows [`ChildOf`]
/// upwards for at most [`MAX_TEXT_SCALER_DEPTH`] links; `None` means
/// no ancestor carries a scaler and the caller uses its global factor.
#[must_use]
pub fn nearest_text_scaler(
    entity: Entity,
    scalers: &Query<&TextScaler>,
    parents: &Query<&ChildOf>,
) -> Option<TextScaler> {
    let mut current = Some(entity);
    for _ in 0..=MAX_TEXT_SCALER_DEPTH {
        let node = current?;
        if let Ok(scaler) = scalers.get(node) {
            return Some(scaler.clone());
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        TextScaler, compose_text_scale, identity_factor, sanitize_text_scale_bounds,
        sanitize_text_scale_factor,
    };

    fn double_factor(factor: f32) -> f32 {
        factor * 2.0
    }

    fn nan_factor(_factor: f32) -> f32 {
        f32::NAN
    }

    fn zero_factor(_factor: f32) -> f32 {
        0.0
    }

    #[test]
    fn linear_and_no_scaling_replace_the_inherited_factor() {
        // Flutter `text_scaler.dart:26,32`: `linear(f)` scales by `f`
        // and `noScaling` by `1.0`, whatever the ambient scaler was —
        // a subtree scaler replaces (never multiplies) the inherited
        // one, so `Linear(2.0)` under an inherited `3.0` yields `2.0`.
        assert_eq!(TextScaler::linear(2.0).scale(14.0), 28.0);
        assert_eq!(TextScaler::no_scaling().scale(14.0), 14.0);
        assert_eq!(TextScaler::no_scaling().resolve_factor(2.0), 1.0);
        assert_eq!(TextScaler::linear(2.0).resolve_factor(3.0), 2.0);
        assert_eq!(TextScaler::linear(2.0).scale_with(14.0, 3.0), 28.0);
    }

    #[test]
    fn zero_is_a_legal_factor_and_non_finite_values_sanitise_to_one() {
        // `text_scaler.dart:79` asserts only `factor >= 0`: `linear(0)`
        // is legal and scales to zero; non-finite or negative values
        // degrade to the neutral `1.0` through the central rule.
        assert_eq!(sanitize_text_scale_factor(0.0), 0.0);
        assert_eq!(sanitize_text_scale_factor(1.5), 1.5);
        assert_eq!(sanitize_text_scale_factor(5.0), 5.0);
        assert_eq!(sanitize_text_scale_factor(-2.0), 1.0);
        assert_eq!(sanitize_text_scale_factor(f32::NAN), 1.0);
        assert_eq!(sanitize_text_scale_factor(f32::INFINITY), 1.0);
        assert_eq!(TextScaler::linear(0.0).resolve_factor(2.0), 0.0);
        assert_eq!(TextScaler::linear(0.0).scale(14.0), 0.0);
        // Direct variant literals bypass the constructors; reads re-sanitise.
        assert_eq!(TextScaler::Linear(-2.0).resolve_factor(5.0), 1.0);
        assert_eq!(TextScaler::Linear(f32::NAN).resolve_factor(5.0), 1.0);
    }

    #[test]
    fn custom_maps_the_inherited_factor_through_the_function() {
        // The simplified Flutter custom-scaler hook: the function sees
        // the (sanitised) inherited factor, and its result is sanitised
        // like any other factor (NaN -> 1.0, 0.0 stays 0.0).
        let doubled = TextScaler::custom(double_factor);
        assert_eq!(doubled.resolve_factor(1.5), 3.0);
        assert_eq!(doubled.scale(10.0), 20.0);
        assert_eq!(doubled, TextScaler::Custom(double_factor));
        assert_eq!(TextScaler::custom(nan_factor).resolve_factor(2.0), 1.0);
        assert_eq!(TextScaler::custom(nan_factor).scale(10.0), 10.0);
        assert_eq!(TextScaler::custom(zero_factor).resolve_factor(2.0), 0.0);
        assert_eq!(TextScaler::custom(zero_factor).scale(10.0), 0.0);
    }

    #[test]
    fn clamped_caps_the_inner_resolution() {
        // Flutter `_ClampedTextScaler.scale` clamps the wrapped
        // scaler's result (`text_scaler.dart:127-131`): clamping a
        // constant `Linear(2.0)` at 1.5 yields 1.5 for every inherited
        // factor.
        let capped = TextScaler::clamped(0.5, 1.5, TextScaler::linear(2.0));
        assert_eq!(capped.resolve_factor(1.0), 1.5);
        assert_eq!(capped.resolve_factor(9.0), 1.5);
        let floored = TextScaler::clamped(0.5, 1.5, TextScaler::linear(0.1));
        assert_eq!(floored.resolve_factor(1.0), 0.5);

        // `NavigationBar` labels clamp at 1.3 (`navigation_bar.dart:31`):
        // `clamped_max` passes the ambient factor through and caps it,
        // so a global 2.0 renders at 1.3x and a global 1.0 passes.
        let scaler = TextScaler::clamped_max(1.3);
        assert_eq!(scaler.resolve_factor(2.0), 1.3);
        assert_eq!(scaler.resolve_factor(1.0), 1.0);
        assert_eq!(scaler.resolve_factor(0.5), 0.5);
        assert_eq!(scaler.scale_with(11.0, 2.0), 11.0 * 1.3);
    }

    #[test]
    fn compose_applies_the_clamp_outside_the_scaler() {
        // WP-7/F10: `clamp.resolve(scaler.resolve_factor(global))`
        // (`text_scaler.dart:62-134` `withClampedTextScaling` wraps the
        // ambient scaler). Acceptance: global 2.0 with a foundation
        // scaler and a 1.3 clamp resolves to 1.3 — the clamp is never
        // suppressed by the nearer scaler.
        let linear = TextScaler::linear(3.0);
        assert_eq!(
            compose_text_scale(2.0, Some(&linear), Some((0.5, 1.3))),
            1.3
        );
        assert_eq!(compose_text_scale(2.0, Some(&linear), None), 3.0);
        assert_eq!(compose_text_scale(2.0, None, Some((0.5, 1.3))), 1.3);
        assert_eq!(compose_text_scale(2.0, None, None), 2.0);
        // A disabled Md3 `noScaling` clamp encodes as (1.0, 1.0).
        assert_eq!(
            compose_text_scale(2.0, Some(&linear), Some((1.0, 1.0))),
            1.0
        );
        // Lower bound lifts a too-small scaler result.
        assert_eq!(
            compose_text_scale(2.0, Some(&TextScaler::linear(0.2)), Some((1.0, 3.0))),
            1.0
        );
        // `clamped_max` pass-through inner clamped again by the outer clamp.
        let pass = TextScaler::clamped_max(2.5);
        assert_eq!(compose_text_scale(2.0, Some(&pass), Some((0.0, 1.3))), 1.3);
    }

    fn degressive_font_size(size: f32) -> f32 {
        if size <= 16.0 {
            size * 1.5
        } else {
            (size - 16.0).mul_add(1.2, 24.0)
        }
    }

    fn negative_size(_size: f32) -> f32 {
        -1.0
    }

    #[test]
    fn no_scaling_equals_linear_one_and_folds_in_clamped() {
        // Flutter `text_scaler.dart:32`: `noScaling` is literally
        // `_LinearTextScaler(1.0)`, so equality and resolution match.
        assert_eq!(TextScaler::NoScaling, TextScaler::linear(1.0));
        assert_eq!(TextScaler::linear(1.0), TextScaler::NoScaling);
        assert_eq!(TextScaler::no_scaling(), TextScaler::Linear(1.0));
        assert_ne!(TextScaler::NoScaling, TextScaler::linear(0.5));
        assert_eq!(
            TextScaler::NoScaling.resolve_factor(3.0).to_bits(),
            TextScaler::linear(1.0).resolve_factor(3.0).to_bits()
        );
        assert_eq!(
            TextScaler::Clamped {
                min: 0.5,
                max: 2.0,
                inner: Box::new(TextScaler::NoScaling),
            },
            TextScaler::Clamped {
                min: 0.5,
                max: 2.0,
                inner: Box::new(TextScaler::linear(1.0)),
            }
        );
    }

    #[test]
    fn clamp_matches_flutter_identity_linear_and_intersection_rules() {
        // `text_scaler.dart:62-75,92-100`: open range returns `this`;
        // equal bounds collapse to `linear(min)`; a linear clamp stays
        // linear with the narrowed factor.
        assert_eq!(
            TextScaler::linear(2.0).clamp(0.0, f32::INFINITY),
            TextScaler::linear(2.0)
        );
        assert_eq!(
            TextScaler::custom(identity_factor).clamp(1.25, 1.25),
            TextScaler::Linear(1.25)
        );
        assert_eq!(
            TextScaler::linear(2.0).clamp(0.5, 1.5),
            TextScaler::Linear(1.5)
        );
        assert_eq!(TextScaler::linear(2.0).clamp(0.5, 3.0).scale(10.0), 20.0);
        assert_eq!(
            TextScaler::no_scaling().clamp(0.25, 0.5),
            TextScaler::Linear(0.5)
        );
        assert_eq!(
            TextScaler::no_scaling().clamp(0.5, 1.5),
            TextScaler::Linear(1.0)
        );

        // `_ClampedTextScaler.clamp`: intersect the ranges; the
        // wrapped scaler survives when non-empty, otherwise collapse
        // to `Linear(old_min.clamp(new_min, new_max))`.
        let pass = TextScaler::custom(identity_factor);
        let base = TextScaler::clamped(0.5, 2.0, pass);
        let widened = base.clamp(0.25, 3.0);
        assert_eq!(widened.resolve_factor(0.8), 0.8);
        assert_eq!(widened.resolve_factor(4.0), 2.0);
        let narrowed = base.clamp(1.0, 1.5);
        assert_eq!(narrowed.resolve_factor(0.5), 1.0);
        assert_eq!(narrowed.resolve_factor(1.25), 1.25);
        assert_eq!(narrowed.resolve_factor(2.0), 1.5);
        // Disjoint or touching ranges collapse to a linear constant.
        assert_eq!(base.clamp(3.0, 4.0), TextScaler::Linear(3.0));
        assert_eq!(base.clamp(0.0, 0.25), TextScaler::Linear(0.25));
        assert_eq!(base.clamp(2.0, 4.0), TextScaler::Linear(2.0));
        // Invalid bounds sanitise to the open range (identity clamp).
        assert_eq!(base.clamp(2.0, 1.0), base);
    }

    #[test]
    fn custom_scale_maps_font_size_and_clamps_per_size() {
        // The Flutter open hook (`text_scaler.dart:34-45,127-131`)
        // sees the font size, not the factor: the degressive curve
        // scales 10 pt by 1.5 and 26 pt by (24 + 12) / 26.
        let scaler = TextScaler::custom_scale(degressive_font_size);
        assert_eq!(scaler.scale(10.0), 15.0);
        assert_eq!(scaler.scale(26.0), 36.0);
        // Replacing semantics: the inherited factor is ignored.
        assert_eq!(scaler.scale_with(10.0, 3.0), 15.0);
        assert_eq!(scaler, TextScaler::CustomScale(degressive_font_size));
        assert_eq!(
            scaler.sanitized(),
            TextScaler::custom_scale(degressive_font_size)
        );
        // Corrupt callback outputs fall back to the input font size.
        assert_eq!(TextScaler::custom_scale(nan_factor).scale(10.0), 10.0);
        assert_eq!(TextScaler::custom_scale(negative_size).scale(10.0), 10.0);
        assert_eq!(
            TextScaler::custom_scale(degressive_font_size).scale(0.0),
            0.0
        );

        // `_ClampedTextScaler.scale` clamps the inner scaled size to
        // `[min * fontSize, max * fontSize]`, not a constant factor.
        let clamped = scaler.clamp(1.1, 1.4);
        assert_eq!(clamped.scale(10.0), 14.0);
        assert_eq!(clamped.scale(26.0), 36.0);
        // At 26 pt the inner curve yields 36 px inside [28.6, 36.4].
        assert_eq!(clamped.scale(16.0), 22.4);
        let tight = TextScaler::custom_scale(degressive_font_size).clamp(1.2, 1.3);
        assert_eq!(tight.scale(10.0), 13.0);
        assert_eq!(tight.scale(26.0), 33.8);
    }

    #[test]
    fn corrupt_factors_sanitise_to_identity_or_open_bounds() {
        assert_eq!(TextScaler::linear(f32::NAN).scale(10.0), 10.0);
        // A sanitised-out linear factor is the constant 1.0 under the
        // replace semantics; the inherited 1.5 no longer leaks through.
        assert_eq!(TextScaler::linear(-2.0).resolve_factor(1.5), 1.0);
        let clamped = TextScaler::clamped(3.0, 1.0, TextScaler::linear(2.0));
        assert_eq!(clamped.resolve_factor(1.0), 2.0);
        // The central bounds rule: valid pairs pass, anything else opens.
        assert_eq!(sanitize_text_scale_bounds(0.5, 1.5), (0.5, 1.5));
        assert_eq!(
            sanitize_text_scale_bounds(0.0, f32::INFINITY),
            (0.0, f32::INFINITY)
        );
        assert_eq!(
            sanitize_text_scale_bounds(f32::NAN, 1.0),
            (0.0, f32::INFINITY)
        );
        assert_eq!(sanitize_text_scale_bounds(2.0, 1.0), (0.0, f32::INFINITY));
        assert_eq!(sanitize_text_scale_bounds(-1.0, 1.0), (0.0, f32::INFINITY));
    }
}
