//! Resolved color scheme generation.

use super::palettes::SchemeVariant;
use super::roles::{ContrastLevel, SemanticToken};
use super::tone_plan::{AccentTones, FixedTones, TonePlan};
use crate::foundations::hct::{HctColor, TonalPalette};
use bevy::color::Color;
use std::cell::RefCell;

/// The brand seed used by [`Md3ColorScheme::brand_light`] and
/// [`Md3ColorScheme::brand_dark`].
///
/// Re-exported from the single canonical definition in
/// [`crate::foundations::theme::DEFAULT_SEED`] (Material green `#388E3C`)
/// so the brand schemes and the runtime theme can never drift apart.
/// Flutter's stock M3 default is the baseline purple instead (see
/// [`Md3ColorScheme::default_light`]).
pub(super) use crate::foundations::theme::DEFAULT_SEED;

/// The M3 baseline purple seed (`#6750A4`) behind the stock defaults.
///
/// Re-exported from [`crate::foundations::theme::BASELINE_SEED`] for the
/// same drift-proofing reason as [`DEFAULT_SEED`].
pub(super) use crate::foundations::theme::BASELINE_SEED;

// Tone plans mirror upstream `Spec2021` (the `ColorSpec2021` tables in
// `material-colors` 0.5, itself a port of `material_color_utilities`),
// resolved through the repository's own `TonePlan` rather than the
// candidate `DynamicScheme`. Nominal tones are per family -- including
// the `Monochrome` overrides and the `Content`/`Fidelity` container
// rules -- and the resolver then applies the upstream `ContrastCurve`,
// `ToneDeltaPair`, `highestSurface`, and two-background rules so the
// resolved tones match Flutter's `ColorScheme.fromSeed` for every
// appearance and contrast level.

/// Number of schemes remembered per thread: light and dark of the app
/// theme, and of one theme scope.
const RECENT_SCHEME_CAPACITY: usize = 4;

/// Arguments of [`Md3ColorScheme::from_seed_with_contrast`].
type SchemeInputs = (Color, bool, f32, SchemeVariant);

thread_local! {
    /// The last generated schemes, most recently used first. Generating one
    /// takes about 0.1 ms, and many systems and builders ask for the same.
    static RECENT_SCHEMES: RefCell<Vec<(SchemeInputs, Md3ColorScheme)>> =
        const { RefCell::new(Vec::new()) };
}

/// A fully resolved Material Design 3 color scheme.
///
/// Every [`SemanticToken::ALL`] role has a concrete color. The scheme is a
/// plain value type: regenerate it with [`Md3ColorScheme::from_seed`] when the
/// appearance, contrast level, variant, or seed changes. The three optional
/// rendering roles ([`Self::scrim`], [`Self::shadow`], and
/// [`Self::surface_tint`]) start unset (`None`) and resolve through their
/// Flutter fallbacks — opaque black for scrim/shadow and
/// [`Self::primary`] for the surface tint — until a host overrides them
/// (mirroring Flutter's `ColorScheme` getters in `color_scheme.dart:1096-1133`).
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct Md3ColorScheme {
    /// Whether the scheme was generated for a dark appearance.
    ///
    /// Flutter stores this as `ColorScheme.brightness`; the crate resolves
    /// appearance at generation time and records the result here.
    pub is_dark: bool,
    /// Brand primary fill.
    pub primary: Color,
    /// Foreground on [`Self::primary`].
    pub on_primary: Color,
    /// Primary container fill.
    pub primary_container: Color,
    /// Foreground on [`Self::primary_container`].
    pub on_primary_container: Color,
    /// Secondary fill.
    pub secondary: Color,
    /// Foreground on [`Self::secondary`].
    pub on_secondary: Color,
    /// Secondary container fill.
    pub secondary_container: Color,
    /// Foreground on [`Self::secondary_container`].
    pub on_secondary_container: Color,
    /// Tertiary fill.
    pub tertiary: Color,
    /// Foreground on [`Self::tertiary`].
    pub on_tertiary: Color,
    /// Tertiary container fill.
    pub tertiary_container: Color,
    /// Foreground on [`Self::tertiary_container`].
    pub on_tertiary_container: Color,
    /// Error fill.
    pub error: Color,
    /// Foreground on [`Self::error`].
    pub on_error: Color,
    /// Error container fill.
    pub error_container: Color,
    /// Foreground on [`Self::error_container`].
    pub on_error_container: Color,
    /// Base surface.
    pub surface: Color,
    /// High-emphasis foreground on surfaces.
    pub on_surface: Color,
    /// Muted foreground on surfaces.
    pub on_surface_variant: Color,
    /// Lowest surface container tier.
    pub surface_container_lowest: Color,
    /// Low surface container tier.
    pub surface_container_low: Color,
    /// Standard surface container tier.
    pub surface_container: Color,
    /// High surface container tier.
    pub surface_container_high: Color,
    /// Highest surface container tier.
    pub surface_container_highest: Color,
    /// Strong outline and focus ring.
    pub outline: Color,
    /// Subtle divider and hairline.
    pub outline_variant: Color,
    /// Inverted surface.
    pub inverse_surface: Color,
    /// Foreground on [`Self::inverse_surface`].
    pub inverse_on_surface: Color,
    /// Accent on [`Self::inverse_surface`].
    pub inverse_primary: Color,
    /// Primary fixed accent.
    pub primary_fixed: Color,
    /// Dimmed primary fixed accent.
    pub primary_fixed_dim: Color,
    /// Foreground on [`Self::primary_fixed`].
    pub on_primary_fixed: Color,
    /// Lower-emphasis foreground on [`Self::primary_fixed`].
    pub on_primary_fixed_variant: Color,
    /// Secondary fixed accent.
    pub secondary_fixed: Color,
    /// Dimmed secondary fixed accent.
    pub secondary_fixed_dim: Color,
    /// Foreground on [`Self::secondary_fixed`].
    pub on_secondary_fixed: Color,
    /// Lower-emphasis foreground on [`Self::secondary_fixed`].
    pub on_secondary_fixed_variant: Color,
    /// Tertiary fixed accent.
    pub tertiary_fixed: Color,
    /// Dimmed tertiary fixed accent.
    pub tertiary_fixed_dim: Color,
    /// Foreground on [`Self::tertiary_fixed`].
    pub on_tertiary_fixed: Color,
    /// Lower-emphasis foreground on [`Self::tertiary_fixed`].
    pub on_tertiary_fixed_variant: Color,
    /// Dimmed surface.
    pub surface_dim: Color,
    /// Brightened surface.
    pub surface_bright: Color,
    /// Optional shadow colour.
    ///
    /// `None` resolves to opaque black, matching Flutter's
    /// `ColorScheme.shadow` getter (`color_scheme.dart:1096-1099`).
    pub shadow: Option<Color>,
    /// Optional modal scrim colour.
    ///
    /// `None` resolves to opaque black, matching Flutter's
    /// `ColorScheme.scrim` getter (`color_scheme.dart:1101-1104`).
    pub scrim: Option<Color>,
    /// Optional surface tint colour.
    ///
    /// `None` resolves to [`Self::primary`], matching Flutter's
    /// `ColorScheme.surfaceTint` getter (`color_scheme.dart:1129-1133`).
    /// There is deliberately no [`SemanticToken`] for this role; it is
    /// overridden through this field or
    /// [`Md3ColorScheme::with_surface_tint`].
    pub surface_tint: Option<Color>,
}

/// Compares schemes by their *resolved* colours, like Flutter's
/// `ColorScheme.==` over its getters (`color_scheme.dart:1390-1395`).
///
/// A scheme whose optional scrim/shadow/surface-tint overrides are
/// unset resolves to the same colours as one storing those fallbacks
/// explicitly (`None` vs `Some(black)`, or a `None` tint where the
/// other side stores the current `primary`), so those two compare
/// equal even though their stored `Option`s differ. `Hash` is not
/// implemented for the scheme (it never was), so no hash/equality
/// consistency obligation arises.
impl PartialEq for Md3ColorScheme {
    fn eq(&self, other: &Self) -> bool {
        self.is_dark == other.is_dark
            && SemanticToken::ALL
                .iter()
                .all(|&token| self.color(token) == other.color(token))
            && self.color(SemanticToken::Scrim) == other.color(SemanticToken::Scrim)
            && self.color(SemanticToken::Shadow) == other.color(SemanticToken::Shadow)
            && self.surface_tint() == other.surface_tint()
    }
}

impl Md3ColorScheme {
    /// Generates a scheme from a seed color.
    ///
    /// `is_dark` selects the appearance, `contrast` selects the tone plan, and
    /// `variant` selects how the seed is spread across the palettes. The tone
    /// plan is resolved with the upstream `Spec2021` contrast curves and
    /// per-family nominal tones, so every role matches Flutter's
    /// `ColorScheme.fromSeed` and every
    /// pair in [`TEXT_CONTRAST_PAIRS`] and [`UI_CONTRAST_PAIRS`] holds by
    /// construction. Each role is snapped to the 8-bit ARGB grid upstream uses,
    /// which keeps every surface and foreground color byte-identical to
    /// Flutter's scheme.
    #[must_use]
    pub fn from_seed(
        seed: Color,
        is_dark: bool,
        contrast: ContrastLevel,
        variant: SchemeVariant,
    ) -> Self {
        Self::from_seed_with_contrast(seed, is_dark, contrast.value(), variant)
    }

    /// Generates a scheme from a seed at a continuous contrast level.
    ///
    /// Mirrors Flutter's `ColorScheme.fromSeed(contrastLevel: …)`
    /// (`color_scheme.dart:268-272,1973-1977`): `contrast` is Flutter's
    /// continuous `-1.0..=1.0` level (`0.0` normal, `-1.0` lowest,
    /// `1.0` highest), interpolated piecewise-linearly through the
    /// upstream `ContrastCurve` anchors. Out-of-range values clamp to
    /// the nearest end and `NaN` counts as standard (`0.0`), matching
    /// [`ContrastLevel::from_contrast_level`]'s sanitisation. The three
    /// preset levels are bit-identical to the corresponding
    /// [`Self::from_seed`] calls — `0.0` is
    /// [`ContrastLevel::Standard`], `0.5` is [`ContrastLevel::Medium`],
    /// `1.0` is [`ContrastLevel::High`], and `-1.0` is
    /// [`ContrastLevel::Low`] — because the curve anchors are exact at
    /// those values and no decreasing-contrast re-solve happens at or
    /// above `0.0`.
    ///
    /// The last generated schemes are remembered per thread, so calling
    /// this again with the same arguments is cheap.
    #[must_use]
    pub fn from_seed_with_contrast(
        seed: Color,
        is_dark: bool,
        contrast: f32,
        variant: SchemeVariant,
    ) -> Self {
        let key = (seed, is_dark, contrast, variant);
        RECENT_SCHEMES.with_borrow_mut(|recent| {
            if let Some(found) = recent.iter().position(|(cached, _)| *cached == key) {
                // Most recently used first, so the oldest entry is dropped.
                recent[..=found].rotate_right(1);
            } else {
                let scheme = Self::generate(seed, is_dark, contrast, variant);
                recent.truncate(RECENT_SCHEME_CAPACITY - 1);
                recent.insert(0, (key, scheme));
            }
            recent[0].1
        })
    }

    /// Calculates the scheme for [`Self::from_seed_with_contrast`].
    fn generate(seed: Color, is_dark: bool, contrast: f32, variant: SchemeVariant) -> Self {
        let seed_hct = HctColor::from_color(seed);
        let palettes = variant.palettes(&seed_hct);
        let error_palette = TonalPalette::new(25.0, 84.0);
        let tones = TonePlan::for_variant(is_dark, contrast, variant, seed_hct.tone, &palettes);

        let (primary, on_primary, primary_container, on_primary_container) =
            accent_roles(palettes.primary, tones.primary_accent);
        let (secondary, on_secondary, secondary_container, on_secondary_container) =
            accent_roles(palettes.secondary, tones.secondary_accent);
        let (tertiary, on_tertiary, tertiary_container, on_tertiary_container) =
            accent_roles(palettes.tertiary, tones.tertiary_accent);
        let (error, on_error, error_container, on_error_container) =
            accent_roles(error_palette, tones.error_accent);

        let surface = role_color(palettes.neutral, tones.surface);
        let surface_dim = role_color(palettes.neutral, tones.surface_dim);
        let surface_bright = role_color(palettes.neutral, tones.surface_bright);
        let containers = tones
            .containers
            .map(|tone| role_color(palettes.neutral, tone));

        let on_surface = role_color(palettes.neutral, tones.on_surface);
        let on_surface_variant = role_color(palettes.neutral_variant, tones.on_surface_variant);
        let outline = role_color(palettes.neutral_variant, tones.outline);
        let outline_variant = role_color(palettes.neutral_variant, tones.outline_variant);

        let inverse_surface = role_color(palettes.neutral, tones.inverse_surface);
        let inverse_on_surface = role_color(palettes.neutral, tones.inverse_on_surface);
        let inverse_primary = role_color(palettes.primary, tones.inverse_primary);

        let (primary_fixed, primary_fixed_dim, on_primary_fixed, on_primary_fixed_variant) =
            fixed_roles(palettes.primary, tones.primary_fixed_tones);
        let (secondary_fixed, secondary_fixed_dim, on_secondary_fixed, on_secondary_fixed_variant) =
            fixed_roles(palettes.secondary, tones.secondary_fixed_tones);
        let (tertiary_fixed, tertiary_fixed_dim, on_tertiary_fixed, on_tertiary_fixed_variant) =
            fixed_roles(palettes.tertiary, tones.tertiary_fixed_tones);

        Self {
            is_dark,
            primary,
            on_primary,
            primary_container,
            on_primary_container,
            secondary,
            on_secondary,
            secondary_container,
            on_secondary_container,
            tertiary,
            on_tertiary,
            tertiary_container,
            on_tertiary_container,
            error,
            on_error,
            error_container,
            on_error_container,
            surface,
            on_surface,
            on_surface_variant,
            surface_container_lowest: containers[0],
            surface_container_low: containers[1],
            surface_container: containers[2],
            surface_container_high: containers[3],
            surface_container_highest: containers[4],
            outline,
            outline_variant,
            inverse_surface,
            inverse_on_surface,
            inverse_primary,
            primary_fixed,
            primary_fixed_dim,
            on_primary_fixed,
            on_primary_fixed_variant,
            secondary_fixed,
            secondary_fixed_dim,
            on_secondary_fixed,
            on_secondary_fixed_variant,
            tertiary_fixed,
            tertiary_fixed_dim,
            on_tertiary_fixed,
            on_tertiary_fixed_variant,
            surface_dim,
            surface_bright,
            shadow: None,
            scrim: None,
            surface_tint: None,
        }
    }

    /// The stock M3 light scheme, matching Flutter's default `ThemeData`.
    ///
    /// Flutter defaults an unseeded `ThemeData` to `_colorSchemeLightM3`
    /// with primary `0xFF6750A4` (`theme_data.dart:444,3380-3382`), so this
    /// generates from [`BASELINE_SEED`] — the same seed
    /// [`crate::foundations::theme::Md3Theme::default`] uses, which makes
    /// `Md3Theme::default().color_scheme()` equal to this scheme. Hosts that
    /// identified with the former green default use [`Self::brand_light`]
    /// (or `Md3Theme::with_default_seed`).
    #[must_use]
    pub fn default_light() -> Self {
        Self::from_seed(
            BASELINE_SEED,
            false,
            ContrastLevel::Standard,
            SchemeVariant::TonalSpot,
        )
    }

    /// The stock M3 dark scheme, matching Flutter's default `ThemeData`.
    ///
    /// Dark counterpart of [`Self::default_light`]: generated from
    /// [`BASELINE_SEED`] (`theme_data.dart:444`; the dark M3 constants sit
    /// beside the light ones at `theme_data.dart:3380` ff.).
    #[must_use]
    pub fn default_dark() -> Self {
        Self::from_seed(
            BASELINE_SEED,
            true,
            ContrastLevel::Standard,
            SchemeVariant::TonalSpot,
        )
    }

    /// The brand-green light scheme (`#388E3C`).
    ///
    /// This is the scheme the crate used to expose as
    /// [`Self::default_light`]; it remains available as the migration path
    /// for hosts identified with the green brand colour, alongside
    /// `Md3Theme::with_default_seed`.
    #[must_use]
    pub fn brand_light() -> Self {
        Self::from_seed(
            DEFAULT_SEED,
            false,
            ContrastLevel::Standard,
            SchemeVariant::TonalSpot,
        )
    }

    /// The brand-green dark scheme (`#388E3C`).
    ///
    /// Dark counterpart of [`Self::brand_light`]; see there for the
    /// migration rationale.
    #[must_use]
    pub fn brand_dark() -> Self {
        Self::from_seed(
            DEFAULT_SEED,
            true,
            ContrastLevel::Standard,
            SchemeVariant::TonalSpot,
        )
    }

    /// Resolves a semantic role to its concrete color.
    ///
    /// [`SemanticToken::Scrim`] and [`SemanticToken::Shadow`] resolve to the
    /// scheme's optional override when one is stored ([`Self::scrim`] /
    /// [`Self::shadow`]) and to opaque black otherwise, matching Flutter's
    /// getters (`color_scheme.dart:1096-1104`); every other role is stored
    /// directly in the scheme.
    #[must_use]
    pub const fn color(&self, token: SemanticToken) -> Color {
        match token {
            SemanticToken::Primary => self.primary,
            SemanticToken::OnPrimary => self.on_primary,
            SemanticToken::PrimaryContainer => self.primary_container,
            SemanticToken::OnPrimaryContainer => self.on_primary_container,
            SemanticToken::Secondary => self.secondary,
            SemanticToken::OnSecondary => self.on_secondary,
            SemanticToken::SecondaryContainer => self.secondary_container,
            SemanticToken::OnSecondaryContainer => self.on_secondary_container,
            SemanticToken::Tertiary => self.tertiary,
            SemanticToken::OnTertiary => self.on_tertiary,
            SemanticToken::TertiaryContainer => self.tertiary_container,
            SemanticToken::OnTertiaryContainer => self.on_tertiary_container,
            SemanticToken::Error => self.error,
            SemanticToken::OnError => self.on_error,
            SemanticToken::ErrorContainer => self.error_container,
            SemanticToken::OnErrorContainer => self.on_error_container,
            SemanticToken::Surface => self.surface,
            SemanticToken::OnSurface => self.on_surface,
            SemanticToken::OnSurfaceVariant => self.on_surface_variant,
            SemanticToken::SurfaceContainerLowest => self.surface_container_lowest,
            SemanticToken::SurfaceContainerLow => self.surface_container_low,
            SemanticToken::SurfaceContainer => self.surface_container,
            SemanticToken::SurfaceContainerHigh => self.surface_container_high,
            SemanticToken::SurfaceContainerHighest => self.surface_container_highest,
            SemanticToken::Outline => self.outline,
            SemanticToken::OutlineVariant => self.outline_variant,
            SemanticToken::InverseSurface => self.inverse_surface,
            SemanticToken::InverseOnSurface => self.inverse_on_surface,
            SemanticToken::InversePrimary => self.inverse_primary,
            SemanticToken::PrimaryFixed => self.primary_fixed,
            SemanticToken::PrimaryFixedDim => self.primary_fixed_dim,
            SemanticToken::OnPrimaryFixed => self.on_primary_fixed,
            SemanticToken::OnPrimaryFixedVariant => self.on_primary_fixed_variant,
            SemanticToken::SecondaryFixed => self.secondary_fixed,
            SemanticToken::SecondaryFixedDim => self.secondary_fixed_dim,
            SemanticToken::OnSecondaryFixed => self.on_secondary_fixed,
            SemanticToken::OnSecondaryFixedVariant => self.on_secondary_fixed_variant,
            SemanticToken::TertiaryFixed => self.tertiary_fixed,
            SemanticToken::TertiaryFixedDim => self.tertiary_fixed_dim,
            SemanticToken::OnTertiaryFixed => self.on_tertiary_fixed,
            SemanticToken::OnTertiaryFixedVariant => self.on_tertiary_fixed_variant,
            SemanticToken::SurfaceDim => self.surface_dim,
            SemanticToken::SurfaceBright => self.surface_bright,
            SemanticToken::Scrim => match self.scrim {
                Some(color) => color,
                None => Color::BLACK,
            },
            SemanticToken::Shadow => match self.shadow {
                Some(color) => color,
                None => Color::BLACK,
            },
        }
    }

    /// Returns Flutter's `ColorScheme.surfaceTint` role.
    ///
    /// Material 3 defaults the surface tint to the primary color
    /// (`color_scheme.dart:1129-1133`): the stored [`Self::surface_tint`]
    /// override wins when set, otherwise the current [`Self::primary`] is
    /// returned, so overriding `primary` (for example through
    /// [`Md3ColorScheme::with_color`]) moves the tint with it. The crate
    /// deliberately stores no separate [`SemanticToken`] for it because
    /// elevation is expressed through the surface container ladder and
    /// [`crate::foundations::elevation::apply_surface_tint`].
    #[must_use]
    pub const fn surface_tint(&self) -> Color {
        match self.surface_tint {
            Some(color) => color,
            None => self.primary,
        }
    }
}

/// Text role pairs that must satisfy the contrast level's text target.
///
/// Each entry is `(background, foreground)`. The target is
/// [`ContrastLevel::min_text_ratio`]: `4.5:1` for `Standard`/`Medium`,
/// `7.0:1` for `High`, and the reduced low-curve floor (`3.0:1`) for
/// `Low`, whose upstream requirements intentionally sit below `4.5:1`
/// on pairs such as `OnSurfaceVariant`.
pub const TEXT_CONTRAST_PAIRS: [(SemanticToken, SemanticToken); 20] = [
    (SemanticToken::Primary, SemanticToken::OnPrimary),
    (
        SemanticToken::PrimaryContainer,
        SemanticToken::OnPrimaryContainer,
    ),
    (SemanticToken::Secondary, SemanticToken::OnSecondary),
    (
        SemanticToken::SecondaryContainer,
        SemanticToken::OnSecondaryContainer,
    ),
    (SemanticToken::Tertiary, SemanticToken::OnTertiary),
    (
        SemanticToken::TertiaryContainer,
        SemanticToken::OnTertiaryContainer,
    ),
    (SemanticToken::Error, SemanticToken::OnError),
    (
        SemanticToken::ErrorContainer,
        SemanticToken::OnErrorContainer,
    ),
    (SemanticToken::Surface, SemanticToken::OnSurface),
    (SemanticToken::Surface, SemanticToken::OnSurfaceVariant),
    (
        SemanticToken::SurfaceContainerHighest,
        SemanticToken::OnSurface,
    ),
    (
        SemanticToken::SurfaceContainerHighest,
        SemanticToken::OnSurfaceVariant,
    ),
    (
        SemanticToken::InverseSurface,
        SemanticToken::InverseOnSurface,
    ),
    (SemanticToken::InverseSurface, SemanticToken::InversePrimary),
    (SemanticToken::PrimaryFixed, SemanticToken::OnPrimaryFixed),
    (
        SemanticToken::PrimaryFixed,
        SemanticToken::OnPrimaryFixedVariant,
    ),
    (
        SemanticToken::SecondaryFixed,
        SemanticToken::OnSecondaryFixed,
    ),
    (
        SemanticToken::SecondaryFixed,
        SemanticToken::OnSecondaryFixedVariant,
    ),
    (SemanticToken::TertiaryFixed, SemanticToken::OnTertiaryFixed),
    (
        SemanticToken::TertiaryFixed,
        SemanticToken::OnTertiaryFixedVariant,
    ),
];

/// UI boundary pairs that must satisfy [`ContrastLevel::min_ui_ratio`].
///
/// Each entry is `(background, foreground)`: `3.0:1` at
/// `Standard`/`Medium`/`High`, and the reduced low-curve floor
/// (`1.5:1`, upstream `Outline`'s low requirement) at `Low`.
pub const UI_CONTRAST_PAIRS: [(SemanticToken, SemanticToken); 2] = [
    (SemanticToken::Surface, SemanticToken::Outline),
    (
        SemanticToken::SurfaceContainerHighest,
        SemanticToken::Outline,
    ),
];

/// Resolves a palette tone to the role color Flutter would use.
///
/// Upstream resolves every role through `Hct.toInt()`, so a scheme role is
/// always an opaque 8-bit ARGB value. [`TonalPalette::tone_f32`] already
/// materialises exactly that 8-bit `sRGB` value (`Color::srgb_u8` stores
/// `byte / 255`, and re-quantising `byte / 255` through
/// `(value * 255).round() / 255` is the identity for every byte), so no
/// second quantisation pass is applied here.
#[must_use]
fn role_color(palette: TonalPalette, tone: f32) -> Color {
    palette.tone_f32(tone)
}

/// Resolves an accent family (fill, on-fill, container, on-container).
fn accent_roles(palette: TonalPalette, tones: AccentTones) -> (Color, Color, Color, Color) {
    (
        role_color(palette, tones.main),
        role_color(palette, tones.on),
        role_color(palette, tones.container),
        role_color(palette, tones.on_container),
    )
}

/// Resolves a fixed accent family (fill, dim fill, on-fill, on-fill variant).
fn fixed_roles(palette: TonalPalette, tones: FixedTones) -> (Color, Color, Color, Color) {
    (
        role_color(palette, tones.fixed),
        role_color(palette, tones.fixed_dim),
        role_color(palette, tones.on_fixed),
        role_color(palette, tones.on_fixed_variant),
    )
}

#[cfg(test)]
mod tests {
    use super::{Md3ColorScheme, RECENT_SCHEME_CAPACITY, RECENT_SCHEMES};
    use crate::foundations::color::SchemeVariant;
    use bevy::color::Color;

    fn remembered() -> usize {
        RECENT_SCHEMES.with_borrow(Vec::len)
    }

    #[test]
    fn a_repeated_scheme_is_remembered() {
        let seed = Color::srgb(0.2, 0.4, 0.6);
        let variant = SchemeVariant::TonalSpot;
        let first = Md3ColorScheme::from_seed_with_contrast(seed, false, 0.0, variant);
        assert_eq!(remembered(), 1);
        let again = Md3ColorScheme::from_seed_with_contrast(seed, false, 0.0, variant);
        assert_eq!(remembered(), 1);
        assert_eq!(first, again);
        assert_eq!(first, Md3ColorScheme::generate(seed, false, 0.0, variant));
    }

    #[test]
    fn every_argument_selects_its_own_scheme() {
        let seed = Color::srgb(0.2, 0.4, 0.6);
        let inputs = [
            (seed, false, 0.0, SchemeVariant::TonalSpot),
            (
                Color::srgb(0.6, 0.4, 0.2),
                false,
                0.0,
                SchemeVariant::TonalSpot,
            ),
            (seed, true, 0.0, SchemeVariant::TonalSpot),
            (seed, false, 1.0, SchemeVariant::TonalSpot),
            (seed, false, 0.0, SchemeVariant::Monochrome),
        ];
        assert!(
            inputs.len() > RECENT_SCHEME_CAPACITY,
            "covers dropped entries"
        );
        for _ in 0..2 {
            for (seed, is_dark, contrast, variant) in inputs {
                assert_eq!(
                    Md3ColorScheme::from_seed_with_contrast(seed, is_dark, contrast, variant),
                    Md3ColorScheme::generate(seed, is_dark, contrast, variant),
                );
                assert!(remembered() <= RECENT_SCHEME_CAPACITY);
            }
        }
    }
}
