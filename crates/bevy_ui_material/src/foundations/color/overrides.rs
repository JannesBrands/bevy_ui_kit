//! Per-role colour overrides, scheme interpolation, and the override
//! fingerprint packed into the theme's scheme cache key.
//!
//! Flutter customises a scheme per role (`ColorScheme.fromSeed` named
//! parameters in `color_scheme.dart:268-334`), copies it with one nullable
//! argument per role (`copyWith`, `color_scheme.dart:1159`), and interpolates
//! between two schemes role by role (`ColorScheme.lerp`,
//! `color_scheme.dart:1281-1336`).
//!
//! This module is the crate's Bevy-flavoured equivalent:
//! [`Md3Theme`](crate::foundations::theme::Md3Theme) carries an ordered
//! `Vec<(SemanticToken, Color)>` that [`apply_color_overrides`] folds over the
//! seed-generated scheme through [`Md3ColorScheme::with_color`].
//!
//! [`Md3ColorScheme::lerp`] mixes two schemes for future theme transitions.
//!
//! Keeping the exhaustive per-role matches here leaves `scheme.rs` (scheme
//! generation) and `theme.rs` (runtime resource) at their core jobs.

use super::quantise_channel_u8;
use super::roles::SemanticToken;
use super::scheme::Md3ColorScheme;
use bevy::color::Color;
use bevy_ui_foundation::numeric::{fraction_or, lerp_srgba};

/// FNV-1a 64 offset basis used as the empty-override fingerprint.
const FINGERPRINT_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a 64 prime mixed into the fingerprint per byte.
const FINGERPRINT_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Inserts `color` for `token`, replacing any earlier override for the same
/// role in place.
///
/// Re-adding a role therefore keeps the list at one entry per role (the
/// Flutter `fromSeed` named-parameter model) and the last value wins, while
/// the role keeps its original position for fingerprint stability.
#[allow(
    clippy::redundant_pub_crate,
    reason = "the pub(crate) visibility is widened through the color module re-export used by foundations::theme"
)]
pub(crate) fn upsert_color_override(
    overrides: &mut Vec<(SemanticToken, Color)>,
    token: SemanticToken,
    color: Color,
) {
    for entry in overrides.iter_mut() {
        if entry.0 == token {
            entry.1 = color;
            return;
        }
    }
    overrides.push((token, color));
}

/// Folds `overrides` over `scheme` in list order through
/// [`Md3ColorScheme::with_color`].
#[must_use]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the pub(crate) visibility is widened through the color module re-export used by foundations::theme"
)]
pub(crate) fn apply_color_overrides(
    mut scheme: Md3ColorScheme,
    overrides: &[(SemanticToken, Color)],
) -> Md3ColorScheme {
    for &(token, color) in overrides {
        scheme = scheme.with_color(token, Some(color));
    }
    scheme
}

/// Fingerprints an override list for [`crate::foundations::theme::Md3Theme`]'s
/// (crate-private) scheme cache key.
///
/// The hash walks each `(token, colour)` pair in list order mixing the
/// token's stable index and the colour's four channels quantised to 8-bit
/// steps — the same ARGB grid Flutter colours live on, and the grid the
/// cache key already uses for the seed.
///
/// It is a plain FNV-1a fold, so equal lists always fingerprint equally and
/// any role/colour change changes the fingerprint (up to the quantisation
/// granularity).
#[must_use]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the pub(crate) visibility is widened through the color module re-export used by foundations::theme"
)]
pub(crate) fn color_overrides_fingerprint(overrides: &[(SemanticToken, Color)]) -> u64 {
    let mut hash = FINGERPRINT_OFFSET;
    for &(token, color) in overrides {
        let srgba = color.to_srgba();
        let bytes = [
            token_index(token),
            quantise_channel_u8(srgba.red),
            quantise_channel_u8(srgba.green),
            quantise_channel_u8(srgba.blue),
            quantise_channel_u8(srgba.alpha),
        ];
        for byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FINGERPRINT_PRIME);
        }
    }
    hash
}

/// Stable per-token index mixed into the override fingerprint.
///
/// Declaration order, matching [`SemanticToken::ALL`] followed by the two
/// optional rendering roles. Fingerprints only need to agree within one
/// process/one build, so appending future roles at the end stays safe.
const fn token_index(token: SemanticToken) -> u8 {
    match token {
        SemanticToken::Primary => 0,
        SemanticToken::OnPrimary => 1,
        SemanticToken::PrimaryContainer => 2,
        SemanticToken::OnPrimaryContainer => 3,
        SemanticToken::Secondary => 4,
        SemanticToken::OnSecondary => 5,
        SemanticToken::SecondaryContainer => 6,
        SemanticToken::OnSecondaryContainer => 7,
        SemanticToken::Tertiary => 8,
        SemanticToken::OnTertiary => 9,
        SemanticToken::TertiaryContainer => 10,
        SemanticToken::OnTertiaryContainer => 11,
        SemanticToken::Error => 12,
        SemanticToken::OnError => 13,
        SemanticToken::ErrorContainer => 14,
        SemanticToken::OnErrorContainer => 15,
        SemanticToken::Surface => 16,
        SemanticToken::OnSurface => 17,
        SemanticToken::OnSurfaceVariant => 18,
        SemanticToken::SurfaceContainerLowest => 19,
        SemanticToken::SurfaceContainerLow => 20,
        SemanticToken::SurfaceContainer => 21,
        SemanticToken::SurfaceContainerHigh => 22,
        SemanticToken::SurfaceContainerHighest => 23,
        SemanticToken::Outline => 24,
        SemanticToken::OutlineVariant => 25,
        SemanticToken::InverseSurface => 26,
        SemanticToken::InverseOnSurface => 27,
        SemanticToken::InversePrimary => 28,
        SemanticToken::PrimaryFixed => 29,
        SemanticToken::PrimaryFixedDim => 30,
        SemanticToken::OnPrimaryFixed => 31,
        SemanticToken::OnPrimaryFixedVariant => 32,
        SemanticToken::SecondaryFixed => 33,
        SemanticToken::SecondaryFixedDim => 34,
        SemanticToken::OnSecondaryFixed => 35,
        SemanticToken::OnSecondaryFixedVariant => 36,
        SemanticToken::TertiaryFixed => 37,
        SemanticToken::TertiaryFixedDim => 38,
        SemanticToken::OnTertiaryFixed => 39,
        SemanticToken::OnTertiaryFixedVariant => 40,
        SemanticToken::SurfaceDim => 41,
        SemanticToken::SurfaceBright => 42,
        SemanticToken::Scrim => 43,
        SemanticToken::Shadow => 44,
    }
}

/// Interpolates one optional scheme role for [`Md3ColorScheme::lerp`].
///
/// Always materialises the mixed colour: like Flutter's
/// `ColorScheme.lerp`, which stores the resolved `shadow`/`scrim`/
/// `surfaceTint` values (`color_scheme.dart:1327-1336`), an interior
/// blend must not keep `None` just because both sides were unset.
///
/// Otherwise a later `with_color(Primary, …)` on the result would silently
/// move the surface tint again.
///
/// The endpoints never reach this helper (`lerp` returns `self`/`other`
/// verbatim at `t = 0/1`), so they stay exact. Callers wrap the result in
/// `Some`.
fn lerp_optional_override(
    from: Option<Color>,
    to: Option<Color>,
    from_fallback: Color,
    to_fallback: Color,
    t: f32,
) -> Color {
    lerp_srgba(from.unwrap_or(from_fallback), to.unwrap_or(to_fallback), t)
}

impl Md3ColorScheme {
    /// Returns this scheme with one role replaced — the crate's fluent
    /// equivalent of Flutter's `ColorScheme.copyWith`
    /// (`color_scheme.dart:1159`), named `with_*` per repo idiom.
    ///
    /// `Some(color)` stores `color` for `token`.
    ///
    /// `None` clears the optional rendering roles [`SemanticToken::Scrim`] /
    /// [`SemanticToken::Shadow`] back to their opaque-black fallback, and
    /// leaves every seed-derived role unchanged: stored roles have no
    /// fallback to return to, since their generated value is the one being
    /// replaced.
    ///
    /// Chain calls to override several roles.
    #[must_use]
    pub const fn with_color(mut self, token: SemanticToken, color: Option<Color>) -> Self {
        match token {
            SemanticToken::Scrim => {
                self.scrim = color;
                return self;
            }
            SemanticToken::Shadow => {
                self.shadow = color;
                return self;
            }
            _ => {}
        }
        if let Some(color) = color {
            *match token {
                SemanticToken::OnPrimary => &mut self.on_primary,
                SemanticToken::PrimaryContainer => &mut self.primary_container,
                SemanticToken::OnPrimaryContainer => &mut self.on_primary_container,
                SemanticToken::Secondary => &mut self.secondary,
                SemanticToken::OnSecondary => &mut self.on_secondary,
                SemanticToken::SecondaryContainer => &mut self.secondary_container,
                SemanticToken::OnSecondaryContainer => &mut self.on_secondary_container,
                SemanticToken::Tertiary => &mut self.tertiary,
                SemanticToken::OnTertiary => &mut self.on_tertiary,
                SemanticToken::TertiaryContainer => &mut self.tertiary_container,
                SemanticToken::OnTertiaryContainer => &mut self.on_tertiary_container,
                SemanticToken::Error => &mut self.error,
                SemanticToken::OnError => &mut self.on_error,
                SemanticToken::ErrorContainer => &mut self.error_container,
                SemanticToken::OnErrorContainer => &mut self.on_error_container,
                SemanticToken::Surface => &mut self.surface,
                SemanticToken::OnSurface => &mut self.on_surface,
                SemanticToken::OnSurfaceVariant => &mut self.on_surface_variant,
                SemanticToken::SurfaceContainerLowest => &mut self.surface_container_lowest,
                SemanticToken::SurfaceContainerLow => &mut self.surface_container_low,
                SemanticToken::SurfaceContainer => &mut self.surface_container,
                SemanticToken::SurfaceContainerHigh => &mut self.surface_container_high,
                SemanticToken::SurfaceContainerHighest => &mut self.surface_container_highest,
                SemanticToken::Outline => &mut self.outline,
                SemanticToken::OutlineVariant => &mut self.outline_variant,
                SemanticToken::InverseSurface => &mut self.inverse_surface,
                SemanticToken::InverseOnSurface => &mut self.inverse_on_surface,
                SemanticToken::InversePrimary => &mut self.inverse_primary,
                SemanticToken::PrimaryFixed => &mut self.primary_fixed,
                SemanticToken::PrimaryFixedDim => &mut self.primary_fixed_dim,
                SemanticToken::OnPrimaryFixed => &mut self.on_primary_fixed,
                SemanticToken::OnPrimaryFixedVariant => &mut self.on_primary_fixed_variant,
                SemanticToken::SecondaryFixed => &mut self.secondary_fixed,
                SemanticToken::SecondaryFixedDim => &mut self.secondary_fixed_dim,
                SemanticToken::OnSecondaryFixed => &mut self.on_secondary_fixed,
                SemanticToken::OnSecondaryFixedVariant => &mut self.on_secondary_fixed_variant,
                SemanticToken::TertiaryFixed => &mut self.tertiary_fixed,
                SemanticToken::TertiaryFixedDim => &mut self.tertiary_fixed_dim,
                SemanticToken::OnTertiaryFixed => &mut self.on_tertiary_fixed,
                SemanticToken::OnTertiaryFixedVariant => &mut self.on_tertiary_fixed_variant,
                SemanticToken::SurfaceDim => &mut self.surface_dim,
                SemanticToken::SurfaceBright => &mut self.surface_bright,
                // Scrim/shadow returned above and never reach this match;
                // they share the primary arm only to complete
                // exhaustiveness without a duplicate slot.
                SemanticToken::Primary | SemanticToken::Scrim | SemanticToken::Shadow => {
                    &mut self.primary
                }
            } = color;
        }
        self
    }

    /// Returns this scheme with the optional surface tint replaced.
    ///
    /// The surface tint has no [`SemanticToken`], so it cannot go through
    /// [`Self::with_color`]: `Some(color)` stores the override that
    /// [`Self::surface_tint`] resolves to (Flutter's `surfaceTint`
    /// parameter, `color_scheme.dart:318,415`), and `None` clears it back
    /// to the [`Self::primary`] fallback (`color_scheme.dart:1129-1133`).
    #[must_use]
    pub const fn with_surface_tint(mut self, tint: Option<Color>) -> Self {
        self.surface_tint = tint;
        self
    }

    /// Linearly interpolates between this scheme and `other` at `t`,
    /// role by role.
    ///
    /// Mirrors Flutter's `ColorScheme.lerp` (`color_scheme.dart:1281-1336`):
    /// every colour role is lerped in sRGB space. `t` is clamped to
    /// `0.0..=1.0`, and a non-finite `t` counts as `0.0`.
    ///
    /// sRGB is used rather than Bevy's per-space `Color::mix`, because
    /// Flutter's `Color.lerp` interpolates the ARGB channels and a scheme
    /// must not change interpolation space depending on how a colour was
    /// constructed.
    ///
    /// The optional scrim/shadow/surface-tint roles interpolate through
    /// their resolved fallbacks and are materialised as `Some` in the
    /// interior (`0.0 < t < 1.0`), even when both sides were unset. The
    /// appearance flips at the midpoint (`t < 0.5` keeps this scheme's
    /// `is_dark`).
    ///
    /// The endpoints are exact: `lerp(other, 0.0)` returns `self` and
    /// `lerp(other, 1.0)` returns `other`, stored optionals included.
    ///
    /// This is a pure value operation — no theme-transition machinery is
    /// built on it yet.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = fraction_or(t, 0.0);
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return other;
        }
        let mix = |from: Color, to: Color| lerp_srgba(from, to, t);
        Self {
            is_dark: if t < 0.5 { self.is_dark } else { other.is_dark },
            primary: mix(self.primary, other.primary),
            on_primary: mix(self.on_primary, other.on_primary),
            primary_container: mix(self.primary_container, other.primary_container),
            on_primary_container: mix(self.on_primary_container, other.on_primary_container),
            secondary: mix(self.secondary, other.secondary),
            on_secondary: mix(self.on_secondary, other.on_secondary),
            secondary_container: mix(self.secondary_container, other.secondary_container),
            on_secondary_container: mix(self.on_secondary_container, other.on_secondary_container),
            tertiary: mix(self.tertiary, other.tertiary),
            on_tertiary: mix(self.on_tertiary, other.on_tertiary),
            tertiary_container: mix(self.tertiary_container, other.tertiary_container),
            on_tertiary_container: mix(self.on_tertiary_container, other.on_tertiary_container),
            error: mix(self.error, other.error),
            on_error: mix(self.on_error, other.on_error),
            error_container: mix(self.error_container, other.error_container),
            on_error_container: mix(self.on_error_container, other.on_error_container),
            surface: mix(self.surface, other.surface),
            on_surface: mix(self.on_surface, other.on_surface),
            on_surface_variant: mix(self.on_surface_variant, other.on_surface_variant),
            surface_container_lowest: mix(
                self.surface_container_lowest,
                other.surface_container_lowest,
            ),
            surface_container_low: mix(self.surface_container_low, other.surface_container_low),
            surface_container: mix(self.surface_container, other.surface_container),
            surface_container_high: mix(self.surface_container_high, other.surface_container_high),
            surface_container_highest: mix(
                self.surface_container_highest,
                other.surface_container_highest,
            ),
            outline: mix(self.outline, other.outline),
            outline_variant: mix(self.outline_variant, other.outline_variant),
            inverse_surface: mix(self.inverse_surface, other.inverse_surface),
            inverse_on_surface: mix(self.inverse_on_surface, other.inverse_on_surface),
            inverse_primary: mix(self.inverse_primary, other.inverse_primary),
            primary_fixed: mix(self.primary_fixed, other.primary_fixed),
            primary_fixed_dim: mix(self.primary_fixed_dim, other.primary_fixed_dim),
            on_primary_fixed: mix(self.on_primary_fixed, other.on_primary_fixed),
            on_primary_fixed_variant: mix(
                self.on_primary_fixed_variant,
                other.on_primary_fixed_variant,
            ),
            secondary_fixed: mix(self.secondary_fixed, other.secondary_fixed),
            secondary_fixed_dim: mix(self.secondary_fixed_dim, other.secondary_fixed_dim),
            on_secondary_fixed: mix(self.on_secondary_fixed, other.on_secondary_fixed),
            on_secondary_fixed_variant: mix(
                self.on_secondary_fixed_variant,
                other.on_secondary_fixed_variant,
            ),
            tertiary_fixed: mix(self.tertiary_fixed, other.tertiary_fixed),
            tertiary_fixed_dim: mix(self.tertiary_fixed_dim, other.tertiary_fixed_dim),
            on_tertiary_fixed: mix(self.on_tertiary_fixed, other.on_tertiary_fixed),
            on_tertiary_fixed_variant: mix(
                self.on_tertiary_fixed_variant,
                other.on_tertiary_fixed_variant,
            ),
            surface_dim: mix(self.surface_dim, other.surface_dim),
            surface_bright: mix(self.surface_bright, other.surface_bright),
            shadow: Some(lerp_optional_override(
                self.shadow,
                other.shadow,
                Color::BLACK,
                Color::BLACK,
                t,
            )),
            scrim: Some(lerp_optional_override(
                self.scrim,
                other.scrim,
                Color::BLACK,
                Color::BLACK,
                t,
            )),
            surface_tint: Some(lerp_optional_override(
                self.surface_tint,
                other.surface_tint,
                self.primary,
                other.primary,
                t,
            )),
        }
    }
}
