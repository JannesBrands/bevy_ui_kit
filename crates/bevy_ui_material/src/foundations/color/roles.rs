//! Semantic color roles and contrast levels.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// A semantic color role of the Material Design 3 color system.
///
/// The enum covers the 26 standard roles, the 17 seed-derived add-on roles
/// (inverse, fixed accent, surface dim/bright), plus the two optional
/// rendering roles [`Self::Scrim`] and [`Self::Shadow`].
///
/// [`Self::ALL`] lists the 43 roles generated from the seed that a
/// `Md3ColorScheme` always stores.
///
/// Scrim/shadow are not seed-derived, so they stay out of `ALL` and are
/// stored per scheme only as optional overrides (`Md3ColorScheme::scrim` /
/// `shadow`) that fall back to opaque black — Flutter's
/// `ColorScheme.scrim` / `shadow` getters (`color_scheme.dart:1096-1104`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum SemanticToken {
    /// Brand primary, used for high-emphasis actions.
    Primary,
    /// Foreground on [`Self::Primary`].
    OnPrimary,
    /// Lower-emphasis primary container fill.
    PrimaryContainer,
    /// Foreground on [`Self::PrimaryContainer`].
    OnPrimaryContainer,
    /// Secondary brand for tonal actions.
    Secondary,
    /// Foreground on [`Self::Secondary`].
    OnSecondary,
    /// Lower-emphasis secondary container fill.
    SecondaryContainer,
    /// Foreground on [`Self::SecondaryContainer`].
    OnSecondaryContainer,
    /// Tertiary accent for contrasting emphasis.
    Tertiary,
    /// Foreground on [`Self::Tertiary`].
    OnTertiary,
    /// Lower-emphasis tertiary container fill.
    TertiaryContainer,
    /// Foreground on [`Self::TertiaryContainer`].
    OnTertiaryContainer,
    /// Destructive and validation-error fill.
    Error,
    /// Foreground on [`Self::Error`].
    OnError,
    /// Lower-emphasis error container fill.
    ErrorContainer,
    /// Foreground on [`Self::ErrorContainer`].
    OnErrorContainer,
    /// Base background for the application shell.
    Surface,
    /// High-emphasis foreground on [`Self::Surface`].
    OnSurface,
    /// Muted foreground on surface tiers.
    OnSurfaceVariant,
    /// Lowest surface container tier.
    SurfaceContainerLowest,
    /// Low surface container tier.
    SurfaceContainerLow,
    /// Standard surface container tier.
    SurfaceContainer,
    /// High surface container tier (cards, menus).
    SurfaceContainerHigh,
    /// Highest surface container tier (dialogs, sheets).
    SurfaceContainerHighest,
    /// Strong outline, focus ring, and border role.
    Outline,
    /// Subtle divider and hairline role.
    OutlineVariant,
    /// Inverted background, used by snackbars and tooltips.
    InverseSurface,
    /// Foreground on [`Self::InverseSurface`].
    InverseOnSurface,
    /// Primary accent on [`Self::InverseSurface`].
    InversePrimary,
    /// Primary accent that is stable across light and dark appearances.
    PrimaryFixed,
    /// Dimmed variant of [`Self::PrimaryFixed`].
    PrimaryFixedDim,
    /// Foreground on [`Self::PrimaryFixed`].
    OnPrimaryFixed,
    /// Lower-emphasis foreground on [`Self::PrimaryFixed`].
    OnPrimaryFixedVariant,
    /// Secondary accent that is stable across light and dark appearances.
    SecondaryFixed,
    /// Dimmed variant of [`Self::SecondaryFixed`].
    SecondaryFixedDim,
    /// Foreground on [`Self::SecondaryFixed`].
    OnSecondaryFixed,
    /// Lower-emphasis foreground on [`Self::SecondaryFixed`].
    OnSecondaryFixedVariant,
    /// Tertiary accent that is stable across light and dark appearances.
    TertiaryFixed,
    /// Dimmed variant of [`Self::TertiaryFixed`].
    TertiaryFixedDim,
    /// Foreground on [`Self::TertiaryFixed`].
    OnTertiaryFixed,
    /// Lower-emphasis foreground on [`Self::TertiaryFixed`].
    OnTertiaryFixedVariant,
    /// Dimmed surface used for de-emphasised backgrounds.
    SurfaceDim,
    /// Brightened surface used for raised backgrounds.
    SurfaceBright,
    /// Scrim color for modal overlays. Stored per scheme only as the
    /// optional `Md3ColorScheme::scrim` override and resolves to opaque
    /// black when unset; not part of [`Self::ALL`].
    Scrim,
    /// Shadow color. Stored per scheme only as the optional
    /// `Md3ColorScheme::shadow` override and resolves to opaque black when
    /// unset; not part of [`Self::ALL`].
    Shadow,
}

impl SemanticToken {
    /// The 43 roles stored in a `Md3ColorScheme`, in stable declaration order.
    pub const ALL: [Self; 43] = [
        Self::Primary,
        Self::OnPrimary,
        Self::PrimaryContainer,
        Self::OnPrimaryContainer,
        Self::Secondary,
        Self::OnSecondary,
        Self::SecondaryContainer,
        Self::OnSecondaryContainer,
        Self::Tertiary,
        Self::OnTertiary,
        Self::TertiaryContainer,
        Self::OnTertiaryContainer,
        Self::Error,
        Self::OnError,
        Self::ErrorContainer,
        Self::OnErrorContainer,
        Self::Surface,
        Self::OnSurface,
        Self::OnSurfaceVariant,
        Self::SurfaceContainerLowest,
        Self::SurfaceContainerLow,
        Self::SurfaceContainer,
        Self::SurfaceContainerHigh,
        Self::SurfaceContainerHighest,
        Self::Outline,
        Self::OutlineVariant,
        Self::InverseSurface,
        Self::InverseOnSurface,
        Self::InversePrimary,
        Self::PrimaryFixed,
        Self::PrimaryFixedDim,
        Self::OnPrimaryFixed,
        Self::OnPrimaryFixedVariant,
        Self::SecondaryFixed,
        Self::SecondaryFixedDim,
        Self::OnSecondaryFixed,
        Self::OnSecondaryFixedVariant,
        Self::TertiaryFixed,
        Self::TertiaryFixedDim,
        Self::OnTertiaryFixed,
        Self::OnTertiaryFixedVariant,
        Self::SurfaceDim,
        Self::SurfaceBright,
    ];

    /// Reports whether this role is generated from the seed per scheme.
    ///
    /// Only [`Self::Scrim`] and [`Self::Shadow`] are not: they are optional
    /// per-scheme overrides (`Md3ColorScheme::scrim` / `shadow`) resolving
    /// to opaque black when unset, and they stay out of [`Self::ALL`].
    #[must_use]
    pub const fn is_scheme_backed(self) -> bool {
        !matches!(self, Self::Scrim | Self::Shadow)
    }
}

/// The contrast level a scheme is generated for.
///
/// The presets map onto Flutter's continuous `contrastLevel`
/// (`color_scheme.dart:249-252,1973-1977`): `-1.0` is the lowest
/// (low contrast), `0.0` the default, and `0.5`/`1.0` are medium/high.
///
/// Arbitrary intermediate values are available through
/// `Md3ColorScheme::from_seed_with_contrast` and `Md3Theme::contrast_value`;
/// this enum stays the preset sugar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum ContrastLevel {
    /// Low contrast (`-1.0`): upstream low curves intentionally drop
    /// some pairs below the `4.5:1` text floor (see
    /// [`Self::min_text_ratio`]).
    Low,
    /// Standard contrast: `WCAG` AA text (`>= 4.5:1`).
    #[default]
    Standard,
    /// Medium contrast: still AA text, but stronger separation.
    Medium,
    /// High contrast: `WCAG` AAA text (`>= 7.0:1`).
    High,
}

/// Sanitises a continuous contrast level onto Flutter's `-1.0..=1.0` range.
///
/// `NaN` collapses to the standard level (`0.0`); positive/negative
/// infinity and out-of-range finite values clamp to the nearest end.
#[must_use]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the pub(crate) visibility is widened through the color module re-export used by foundations::theme"
)]
pub(crate) const fn sanitize_contrast_value(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else if value < -1.0 {
        -1.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

/// Quantises a contrast value to `1e-4` steps and returns its bit pattern.
///
/// Used as the scheme-cache key component so sub-quantisation changes
/// (which cannot move a resolved tone across an upstream threshold in
/// practice) do not churn the cache, while every preset and every
/// user-visible step still invalidates it.
#[must_use]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the pub(crate) visibility is widened through the color module re-export used by foundations::theme"
)]
pub(crate) fn contrast_value_cache_bits(value: f32) -> u32 {
    let quantized = (sanitize_contrast_value(value) * 10_000.0).round() / 10_000.0;
    // Normalise `-0.0` (produced by tiny negative inputs) onto `0.0`.
    let quantized = if quantized == 0.0 { 0.0 } else { quantized };
    quantized.to_bits()
}

impl ContrastLevel {
    /// Every contrast level in stable declaration order.
    pub const ALL: [Self; 4] = [Self::Low, Self::Standard, Self::Medium, Self::High];

    /// The continuous Flutter `contrastLevel` this preset stands for.
    #[must_use]
    pub const fn value(self) -> f32 {
        match self {
            Self::Low => -1.0,
            Self::Standard => 0.0,
            Self::Medium => 0.5,
            Self::High => 1.0,
        }
    }

    /// Snaps a continuous contrast level to the nearest preset.
    ///
    /// The value is sanitised onto `-1.0..=1.0` first (`NaN` counts
    /// as standard); exact midpoints between presets
    /// (`-0.5`, `0.25`, `0.75`) snap to the higher-contrast preset.
    #[must_use]
    pub fn from_contrast_level(value: f32) -> Self {
        let value = sanitize_contrast_value(value);
        if value < -0.5 {
            Self::Low
        } else if value < 0.25 {
            Self::Standard
        } else if value < 0.75 {
            Self::Medium
        } else {
            Self::High
        }
    }

    /// Alias for [`Self::from_contrast_level`].
    #[must_use]
    pub fn from_value(value: f32) -> Self {
        Self::from_contrast_level(value)
    }

    /// Minimum contrast ratio required for text pairs at this level.
    ///
    /// `Low` deliberately returns the reduced `3.0:1` floor of the
    /// upstream low curves (e.g. `OnSurfaceVariant`'s low requirement,
    /// `ContrastCurve(3, 4.5, 7, 11)` in `material_color_utilities`)
    /// instead of the `4.5:1` AA floor.
    ///
    /// A low-contrast scheme is *supposed* to sit below `4.5:1` on those
    /// pairs.
    #[must_use]
    pub const fn min_text_ratio(self) -> f32 {
        match self {
            Self::Low => 3.0,
            Self::Standard | Self::Medium => 4.5,
            Self::High => 7.0,
        }
    }

    /// Minimum contrast ratio required for UI boundaries at this level.
    ///
    /// `Low` drops to the upstream `Outline` low requirement (`1.5:1`,
    /// `ContrastCurve(1.5, 3, 4.5, 7)`); every other level keeps the
    /// `3.0:1` boundary floor.
    #[must_use]
    pub const fn min_ui_ratio(self) -> f32 {
        match self {
            Self::Low => 1.5,
            Self::Standard | Self::Medium | Self::High => 3.0,
        }
    }
}
