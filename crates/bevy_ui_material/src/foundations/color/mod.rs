//! Material Design 3 semantic color roles and seed-based scheme generation.
//!
//! A scheme is derived from one seed color: five tonal palettes are built from
//! the seed, a tone plan is selected for the requested appearance and contrast
//! level, and every role is resolved from those two inputs.
//!
//! Roles are exposed as [`SemanticToken`] so widgets never hard-code a color;
//! they ask for a role and let the active scheme resolve it.
//!
//! The tone plan implements upstream `Spec2021` dynamic colors (the
//! `ColorSpec2021` tables in `material-colors` 0.5) inside this crate's own
//! resolver.
//!
//! Every role family's nominal tone — including the `Monochrome` overrides
//! and the `Content`/`Fidelity` container rules — is shaped by three upstream
//! mechanisms:
//!
//! - the `ContrastCurve` requirements against `highestSurface`
//!   (`surfaceBright` in dark, `surfaceDim` in light)
//! - the `ToneDeltaPair` constraints between a role and its container
//! - the two-background solver for the fixed roles
//!
//! The `HCT` solver itself is the candidate crate's `f64` upstream port, so
//! it rounds in-gamut colors the same way upstream's `HctSolver` does at
//! every tone, near-black included.
//!
//! That yields the same resolved tones — and therefore the same colors — as
//! `ColorScheme.fromSeed` in Flutter, including the High Contrast palettes
//! where containers flip light in dark appearance.
//!
//! Roles are materialised on the same opaque 8-bit ARGB grid as upstream's
//! `Hct.toInt()`, so render-space colour management cannot drift a channel
//! that sits near a rounding boundary.
//!
//! The generated scheme therefore enforces the `WCAG 2.1` pairing invariant
//! from the design model through [`TEXT_CONTRAST_PAIRS`] and
//! [`UI_CONTRAST_PAIRS`]:
//!
//! - text pairs reach `>= 4.5:1` at [`ContrastLevel::Standard`] and
//!   [`ContrastLevel::Medium`], and `>= 7.0:1` at [`ContrastLevel::High`]
//! - UI boundaries reach `>= 3.0:1`
//!
//! The upstream contrast curves are stricter than these floors at Medium and
//! High.
//!
//! At [`ContrastLevel::Low`] (and other negative continuous levels) the
//! upstream low curves intentionally drop below those floors — the
//! documented targets are [`ContrastLevel::min_text_ratio`] (`3.0:1`) and
//! [`ContrastLevel::min_ui_ratio`] (`1.5:1`) instead.
//!
//! There is intentionally no deprecated `SurfaceTint` token: the scheme
//! stores the tint as an optional field that falls back to `primary`
//! (Flutter's `surfaceTint` getter, `color_scheme.dart:1129-1133`). Elevation
//! is expressed by surface container tiers and the elevation scale instead.
//!
//! Per-role customisation lives in [`Md3ColorScheme::with_color`] /
//! [`Md3ColorScheme::lerp`] and the theme-level override list applied by
//! [`crate::foundations::theme::Md3Theme::color_scheme`].

mod contrast;
mod overrides;
mod palettes;
mod roles;
mod scheme;
mod tone_plan;

pub use palettes::SchemeVariant;
pub use roles::{ContrastLevel, SemanticToken};
pub use scheme::{Md3ColorScheme, TEXT_CONTRAST_PAIRS, UI_CONTRAST_PAIRS};

pub(crate) use overrides::{
    apply_color_overrides, color_overrides_fingerprint, upsert_color_override,
};
pub(crate) use roles::{contrast_value_cache_bits, sanitize_contrast_value};

pub(crate) use contrast::directional_foreground_tone;

/// Rounds a normalised channel to the nearest 8-bit step (`0..=255`).
///
/// This is the single quantisation helper for the crate: the HCT solver
/// adapter, scheme role materialisation, and the scheme cache key all snap
/// through it so every consumer lands on the same 8-bit ARGB grid.
///
/// Non-finite channels collapse to `0` (`f32_to_u8` saturates a `NaN`
/// product to zero), which cannot occur for solver-produced colours.
pub(crate) fn quantise_channel_u8(value: f32) -> u8 {
    crate::f32_to_u8((value.clamp(0.0, 1.0) * 255.0).round())
}

#[cfg(test)]
mod tests {
    use super::palettes::{VIBRANT_HUES, VIBRANT_SECONDARY_ROTATIONS, rotated_hue};
    use super::scheme::DEFAULT_SEED;
    use super::tone_plan::TonePlan;
    use super::*;
    use crate::foundations::hct::HctColor;
    use crate::foundations::hct::{contrast_ratio, relative_luminance};
    use crate::foundations::theme::BASELINE_SEED;
    use bevy::color::Color;

    /// Upstream `Spec2021` resolved tones for `#388E3C`
    /// (tonal-spot geometry is seed-independent for the neutrals).
    ///
    /// A tuple of `(surface, surface_dim, containers, accent_main,
    /// accent_container, accent_on, accent_on_container, on_surface,
    /// on_surface_variant, outline, outline_variant)`.
    type ReferencePlan = (f32, f32, [f32; 5], f32, f32, f32, f32, f32, f32, f32, f32);

    /// Expected tones per `(is_dark, contrast)` from the upstream package.
    ///
    /// Captured from `MaterialDynamicColors` via
    /// `SchemeTonalSpot(Hct.fromInt(0xff388e3c), …, contrastLevel)`; the
    /// tolerance below covers the HCT round-trip quantisation.
    #[allow(
        clippy::too_many_lines,
        reason = "the eight-row upstream reference table (two appearances × four contrast levels) is data, not logic"
    )]
    fn reference_plan(is_dark: bool, contrast: ContrastLevel) -> ReferencePlan {
        match (is_dark, contrast) {
            (false, ContrastLevel::Low) => (
                98.08,
                86.96,
                [100.0, 96.00, 94.00, 91.90, 90.07],
                48.86,
                86.56,
                99.08,
                51.13,
                40.18,
                51.53,
                72.49,
                86.66,
            ),
            (true, ContrastLevel::Low) => (
                5.83,
                5.83,
                [3.93, 10.16, 12.14, 16.95, 22.05],
                59.91,
                24.48,
                17.05,
                54.97,
                66.84,
                54.70,
                35.70,
                24.41,
            ),
            (false, ContrastLevel::Standard) => (
                98.08,
                86.96,
                [100.0, 96.00, 94.00, 91.90, 90.07],
                40.13,
                90.00,
                100.0,
                30.01,
                10.16,
                30.14,
                49.98,
                80.13,
            ),
            (false, ContrastLevel::Medium) => (
                98.08,
                80.07,
                [100.0, 96.00, 91.90, 87.95, 84.03],
                22.74,
                46.10,
                100.0,
                100.0,
                5.01,
                22.72,
                34.94,
                45.98,
            ),
            (false, ContrastLevel::High) => (
                98.08,
                74.97,
                [100.0, 95.05, 90.07, 85.10, 80.07],
                17.98,
                31.20,
                100.0,
                100.0,
                0.0,
                0.0,
                18.12,
                31.09,
            ),
            (true, ContrastLevel::Standard) => (
                5.83,
                5.83,
                [3.93, 10.16, 12.14, 16.95, 22.05],
                79.90,
                30.01,
                20.15,
                90.00,
                90.07,
                80.13,
                60.09,
                30.14,
            ),
            (true, ContrastLevel::Medium) => (
                5.83,
                5.83,
                [1.96, 11.16, 16.01, 21.05, 26.07],
                87.90,
                59.91,
                14.90,
                0.0,
                100.0,
                87.73,
                72.49,
                59.81,
            ),
            (true, ContrastLevel::High) => (
                5.83,
                5.83,
                [0.0, 12.14, 20.13, 25.09, 30.02],
                94.80,
                78.46,
                0.0,
                3.11,
                100.0,
                100.0,
                94.76,
                78.68,
            ),
        }
    }

    #[test]
    fn tone_plan_matches_material_color_utilities() {
        let seed = HctColor::from_color(DEFAULT_SEED);
        let palettes = SchemeVariant::TonalSpot.palettes(&seed);
        for is_dark in [false, true] {
            for contrast in ContrastLevel::ALL {
                let plan = TonePlan::for_variant(
                    is_dark,
                    contrast.value(),
                    SchemeVariant::TonalSpot,
                    seed.tone,
                    &palettes,
                );
                let (
                    surface,
                    surface_dim,
                    containers,
                    accent_main,
                    accent_container,
                    accent_on,
                    accent_on_container,
                    on_surface,
                    on_surface_variant,
                    outline,
                    outline_variant,
                ) = reference_plan(is_dark, contrast);

                let close = |actual: f32, expected: f32, name: &str| {
                    assert!(
                        (actual - expected).abs() < 0.5,
                        "dark={is_dark} {contrast:?} {name}: {actual} vs {expected}"
                    );
                };
                close(plan.surface, surface, "surface");
                close(plan.surface_dim, surface_dim, "surface_dim");
                for (index, expected) in containers.iter().enumerate() {
                    close(plan.containers[index], *expected, "container");
                }
                close(plan.primary_accent.main, accent_main, "accent_main");
                close(
                    plan.primary_accent.container,
                    accent_container,
                    "accent_container",
                );
                close(plan.primary_accent.on, accent_on, "accent_on");
                close(
                    plan.primary_accent.on_container,
                    accent_on_container,
                    "accent_on_container",
                );
                close(plan.on_surface, on_surface, "on_surface");
                close(
                    plan.on_surface_variant,
                    on_surface_variant,
                    "on_surface_variant",
                );
                close(plan.outline, outline, "outline");
                close(plan.outline_variant, outline_variant, "outline_variant");

                // The High Contrast dark palettes flip their containers light.
                if is_dark && contrast == ContrastLevel::High {
                    assert!(plan.surface_bright > 30.0);
                    assert!(plan.primary_accent.container > 70.0);
                    assert!(plan.primary_accent.on_container < 10.0);
                }
            }
        }
    }

    #[test]
    fn all_roles_resolve_to_opaque_colors() {
        assert_eq!(SemanticToken::ALL.len(), 43);

        let scheme = Md3ColorScheme::default_light();
        for token in SemanticToken::ALL {
            let color = scheme.color(token).to_srgba();
            for channel in [color.red, color.green, color.blue, color.alpha] {
                assert!((0.0..=1.0).contains(&channel), "{token:?} = {channel}");
            }
        }

        assert!(!SemanticToken::Scrim.is_scheme_backed());
        assert!(!SemanticToken::Shadow.is_scheme_backed());
        assert_eq!(scheme.color(SemanticToken::Scrim), Color::BLACK);
        assert_eq!(scheme.color(SemanticToken::Shadow), Color::BLACK);
    }

    #[test]
    fn contrast_pairs_hold_for_every_scheme() {
        for variant in SchemeVariant::ALL {
            for is_dark in [false, true] {
                for contrast in ContrastLevel::ALL {
                    let scheme =
                        Md3ColorScheme::from_seed(DEFAULT_SEED, is_dark, contrast, variant);
                    let text_target = contrast.min_text_ratio();
                    for (background, foreground) in TEXT_CONTRAST_PAIRS {
                        let ratio =
                            contrast_ratio(scheme.color(background), scheme.color(foreground));
                        assert!(
                            ratio >= text_target,
                            "{variant:?} dark={is_dark} {contrast:?}: \
                             {background:?}/{foreground:?} = {ratio}"
                        );
                    }
                    let ui_target = contrast.min_ui_ratio();
                    for (background, foreground) in UI_CONTRAST_PAIRS {
                        let ratio =
                            contrast_ratio(scheme.color(background), scheme.color(foreground));
                        assert!(
                            ratio >= ui_target,
                            "{variant:?} dark={is_dark} {contrast:?}: \
                             {background:?}/{foreground:?} = {ratio}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn stock_defaults_use_the_flutter_baseline_seed_and_brand_uses_green() {
        // Flutter's unseeded `ThemeData` defaults to the fixed
        // `_colorSchemeLightM3` constants with primary `0xFF6750A4`
        // (`theme_data.dart:444,3380-3432`): the stock defaults store
        // those constants verbatim instead of generating from the
        // baseline purple (whose generated primary would be
        // `0xFF65558F`), while the brand schemes keep generating from
        // the former green default `#388E3C`.
        let baseline = Color::srgb_u8(0x67, 0x50, 0xA4);
        let green = Color::srgb_u8(0x38, 0x8E, 0x3C);
        assert_eq!(BASELINE_SEED, baseline);
        assert_eq!(DEFAULT_SEED, green);
        assert_eq!(Md3ColorScheme::default_light().primary, baseline);
        assert_ne!(
            Md3ColorScheme::default_light(),
            Md3ColorScheme::from_seed(
                baseline,
                false,
                ContrastLevel::Standard,
                SchemeVariant::TonalSpot,
            )
        );
        assert_ne!(
            Md3ColorScheme::default_dark(),
            Md3ColorScheme::from_seed(
                baseline,
                true,
                ContrastLevel::Standard,
                SchemeVariant::TonalSpot,
            )
        );
        assert_eq!(
            Md3ColorScheme::brand_light(),
            Md3ColorScheme::from_seed(
                green,
                false,
                ContrastLevel::Standard,
                SchemeVariant::TonalSpot,
            )
        );
        assert_eq!(
            Md3ColorScheme::brand_dark(),
            Md3ColorScheme::from_seed(
                green,
                true,
                ContrastLevel::Standard,
                SchemeVariant::TonalSpot,
            )
        );
        assert_ne!(
            Md3ColorScheme::default_light(),
            Md3ColorScheme::brand_light()
        );
    }

    #[test]
    fn scrim_shadow_and_surface_tint_fall_back_until_overridden() {
        // Flutter getters (color_scheme.dart:1096-1133): shadow/scrim fall
        // back to opaque black and surfaceTint falls back to primary.
        let scheme = Md3ColorScheme::default_light();
        assert_eq!(scheme.scrim, None);
        assert_eq!(scheme.shadow, None);
        assert_eq!(scheme.surface_tint, None);
        assert_eq!(scheme.color(SemanticToken::Scrim), Color::BLACK);
        assert_eq!(scheme.color(SemanticToken::Shadow), Color::BLACK);
        assert_eq!(scheme.surface_tint(), scheme.primary);

        let red = Color::srgb_u8(0xB0, 0x00, 0x00);
        let blue = Color::srgb_u8(0x00, 0x00, 0xB0);
        let green = Color::srgb_u8(0x00, 0xB0, 0x00);
        let yellow = Color::srgb_u8(0xB0, 0xB0, 0x00);
        let overridden = scheme
            .with_color(SemanticToken::Primary, Some(red))
            .with_color(SemanticToken::Scrim, Some(blue))
            .with_color(SemanticToken::Shadow, Some(green));
        assert_eq!(overridden.primary, red);
        // The surface-tint fallback follows an overridden primary.
        assert_eq!(overridden.surface_tint(), red);
        assert_eq!(overridden.scrim, Some(blue));
        assert_eq!(overridden.color(SemanticToken::Scrim), blue);
        assert_eq!(overridden.shadow, Some(green));
        assert_eq!(overridden.color(SemanticToken::Shadow), green);

        // None clears the optional roles back to their fallbacks and
        // leaves seed-derived roles untouched.
        let cleared = overridden
            .with_color(SemanticToken::Primary, None)
            .with_color(SemanticToken::Scrim, None)
            .with_color(SemanticToken::Shadow, None);
        assert_eq!(cleared.primary, red);
        assert_eq!(cleared.scrim, None);
        assert_eq!(cleared.color(SemanticToken::Scrim), Color::BLACK);
        assert_eq!(cleared.shadow, None);
        assert_eq!(cleared.color(SemanticToken::Shadow), Color::BLACK);

        // The tint itself is overridable on the scheme (Flutter's
        // `surfaceTint` parameter, color_scheme.dart:318) and clears back
        // to the primary fallback.
        let tinted = overridden.with_surface_tint(Some(yellow));
        assert_eq!(tinted.surface_tint, Some(yellow));
        assert_eq!(tinted.surface_tint(), yellow);
        assert_eq!(tinted.with_surface_tint(None).surface_tint(), red);
    }

    #[test]
    fn lerp_hits_endpoints_and_mixes_roles() {
        // Flutter `ColorScheme.lerp` (color_scheme.dart:1281-1336) mixes
        // every role and flips brightness at the midpoint.
        let from =
            Md3ColorScheme::default_light().with_color(SemanticToken::Primary, Some(Color::BLACK));
        let to = Md3ColorScheme::default_dark()
            .with_color(SemanticToken::Primary, Some(Color::WHITE))
            .with_color(SemanticToken::Scrim, Some(Color::WHITE));

        assert_eq!(from.lerp(to, 0.0), from);
        assert_eq!(from.lerp(to, 1.0), to);
        assert_eq!(from.lerp(to, -2.0), from);
        assert_eq!(from.lerp(to, 3.0), to);
        assert_eq!(from.lerp(to, f32::NAN), from);

        let quarter = from.lerp(to, 0.25);
        assert!(!quarter.is_dark);
        let grey = |color: Color| color.to_srgba().red;
        assert!((grey(quarter.primary) - 0.25).abs() < 1.0e-6);
        // Scrim interpolates through its black fallback on the `from` side.
        assert!((grey(quarter.color(SemanticToken::Scrim)) - 0.25).abs() < 1.0e-6);

        let half = from.lerp(to, 0.5);
        assert!(half.is_dark);
        assert!((grey(half.primary) - 0.5).abs() < 1.0e-6);
        // Interior blends materialise the optional roles (Flutter
        // `ColorScheme.lerp` stores resolved shadow/scrim/surfaceTint,
        // color_scheme.dart:1327-1336) even when both sides were unset,
        // so a later primary override cannot move the tint again.
        assert_eq!(half.surface_tint, Some(half.surface_tint()));
        assert!((grey(half.surface_tint()) - 0.5).abs() < 1.0e-6);
        assert_eq!(half.scrim, Some(half.color(SemanticToken::Scrim)));
        assert_eq!(half.shadow, Some(half.color(SemanticToken::Shadow)));

        // An explicit tint mixes through its stored value rather than
        // the primary fallback.
        let tinted_from = from.with_surface_tint(Some(Color::BLACK));
        let tinted_half = tinted_from.lerp(to, 0.5);
        assert_eq!(tinted_half.surface_tint, Some(tinted_half.surface_tint()));
        // Black tint mixed with the `to` side's white primary fallback.
        assert!((grey(tinted_half.surface_tint()) - 0.5).abs() < 1.0e-6);
    }

    #[test]
    fn continuous_contrast_matches_preset_schemes_bit_for_bit() {
        // Flutter's continuous `contrastLevel` (`color_scheme.dart:249-252`):
        // the preset anchors 0.0/0.5/1.0/-1.0 must reproduce the enum
        // schemes exactly for every variant, and out-of-range / NaN
        // inputs must clamp/sanitise onto those anchors.
        for variant in SchemeVariant::ALL {
            for is_dark in [false, true] {
                for (value, preset) in [
                    (0.0, ContrastLevel::Standard),
                    (0.5, ContrastLevel::Medium),
                    (1.0, ContrastLevel::High),
                    (-1.0, ContrastLevel::Low),
                ] {
                    let continuous = Md3ColorScheme::from_seed_with_contrast(
                        DEFAULT_SEED,
                        is_dark,
                        value,
                        variant,
                    );
                    let preset_scheme =
                        Md3ColorScheme::from_seed(DEFAULT_SEED, is_dark, preset, variant);
                    assert_eq!(
                        continuous, preset_scheme,
                        "{variant:?} dark={is_dark} {value}"
                    );
                }
                assert_eq!(
                    Md3ColorScheme::from_seed_with_contrast(DEFAULT_SEED, is_dark, 2.0, variant),
                    Md3ColorScheme::from_seed(DEFAULT_SEED, is_dark, ContrastLevel::High, variant)
                );
                assert_eq!(
                    Md3ColorScheme::from_seed_with_contrast(DEFAULT_SEED, is_dark, -2.0, variant),
                    Md3ColorScheme::from_seed(DEFAULT_SEED, is_dark, ContrastLevel::Low, variant)
                );
                assert_eq!(
                    Md3ColorScheme::from_seed_with_contrast(
                        DEFAULT_SEED,
                        is_dark,
                        f32::NAN,
                        variant
                    ),
                    Md3ColorScheme::from_seed(
                        DEFAULT_SEED,
                        is_dark,
                        ContrastLevel::Standard,
                        variant
                    )
                );
            }
        }
    }

    #[test]
    fn intermediate_contrast_levels_interpolate_tones() {
        // Upstream Spec2021 tone curves at -0.5 and 0.25 for `#388E3C`
        // TonalSpot (captured from `MaterialDynamicColors` via
        // `SchemeTonalSpot(Hct.fromInt(0xff388e3c), …, contrastLevel)` in
        // material-colors 0.5): the HCT-round-tripped reference tones,
        // compared with the same 0.5 tolerance as the preset anchors.
        let seed = HctColor::from_color(DEFAULT_SEED);
        let palettes = SchemeVariant::TonalSpot.palettes(&seed);
        let cases = [
            // (is_dark, contrast, surface_dim, accent_main, on_surface)
            (false, -0.5, 86.96, 45.31, 33.81),
            (true, -0.5, 5.83, 61.35, 74.71),
            (false, 0.25, 83.41, 31.20, 10.16),
            (true, 0.25, 5.83, 79.90, 94.00),
        ];
        for (is_dark, contrast, surface_dim, accent_main, on_surface) in cases {
            let plan = TonePlan::for_variant(
                is_dark,
                contrast,
                SchemeVariant::TonalSpot,
                seed.tone,
                &palettes,
            );
            let close = |actual: f32, expected: f32, name: &str| {
                assert!(
                    (actual - expected).abs() < 0.5,
                    "dark={is_dark} contrast={contrast} {name}: {actual} vs {expected}"
                );
            };
            close(plan.surface_dim, surface_dim, "surface_dim");
            close(plan.primary_accent.main, accent_main, "accent_main");
            close(plan.on_surface, on_surface, "on_surface");
        }

        // The light `SurfaceDim` curve (87, 87, 80, 75) interpolates
        // exactly: 0.25 sits halfway between standard 87 and medium 80.
        let plan =
            TonePlan::for_variant(false, 0.25, SchemeVariant::TonalSpot, seed.tone, &palettes);
        assert!((plan.surface_dim - 83.5).abs() < 1.0e-6);
    }

    #[test]
    fn low_contrast_scheme_sits_below_the_standard_text_floor() {
        // Upstream low curves are deliberate: `OnSurfaceVariant`'s low
        // requirement is 3.0 (`ContrastCurve(3, 4.5, 7, 11)`), so a low
        // scheme must *not* be pinned to the 4.5 AA floor — it softens
        // `on_surface` towards the surface instead.
        let standard = Md3ColorScheme::from_seed(
            DEFAULT_SEED,
            false,
            ContrastLevel::Standard,
            SchemeVariant::TonalSpot,
        );
        let low = Md3ColorScheme::from_seed(
            DEFAULT_SEED,
            false,
            ContrastLevel::Low,
            SchemeVariant::TonalSpot,
        );
        let variant_ratio = contrast_ratio(low.surface, low.on_surface_variant);
        assert!(
            variant_ratio < ContrastLevel::Standard.min_text_ratio(),
            "low onSurfaceVariant ratio {variant_ratio} must drop below 4.5"
        );
        assert!(variant_ratio >= ContrastLevel::Low.min_text_ratio());
        assert_ne!(low.on_surface, standard.on_surface);
        assert!(
            relative_luminance(low.on_surface) > relative_luminance(standard.on_surface),
            "low-contrast onSurface must be softer (closer to the surface)"
        );
        assert_ne!(low, standard);
    }

    #[test]
    fn scheme_equality_compares_resolved_colours() {
        // Flutter compares `ColorScheme` getters (`color_scheme.dart:1390-1395`):
        // unset optionals resolve to the same colours as explicitly
        // stored fallbacks, so those schemes are equal even though
        // their stored `Option`s differ.
        let base = Md3ColorScheme::default_light();
        let explicit_fallbacks = base
            .with_color(SemanticToken::Scrim, Some(Color::BLACK))
            .with_color(SemanticToken::Shadow, Some(Color::BLACK))
            .with_surface_tint(Some(base.primary));
        assert_eq!(base.scrim, None);
        assert_eq!(explicit_fallbacks.scrim, Some(Color::BLACK));
        assert_eq!(base, explicit_fallbacks);

        // A genuinely different resolved colour (or appearance) is unequal.
        let different_scrim = base.with_color(SemanticToken::Scrim, Some(Color::WHITE));
        assert_ne!(base, different_scrim);
        assert_ne!(base, Md3ColorScheme::default_dark());
        let different_tint = base.with_surface_tint(Some(Color::srgba(0.0, 0.0, 1.0, 1.0)));
        assert_ne!(base, different_tint);
    }

    #[test]
    fn contrast_level_presets_snap_and_report_values() {
        assert_eq!(ContrastLevel::Low.value(), -1.0);
        assert_eq!(ContrastLevel::Standard.value(), 0.0);
        assert_eq!(ContrastLevel::Medium.value(), 0.5);
        assert_eq!(ContrastLevel::High.value(), 1.0);
        assert_eq!(ContrastLevel::ALL.len(), 4);

        assert_eq!(ContrastLevel::from_contrast_level(-1.0), ContrastLevel::Low);
        assert_eq!(
            ContrastLevel::from_contrast_level(-0.4),
            ContrastLevel::Standard
        );
        assert_eq!(
            ContrastLevel::from_contrast_level(0.25),
            ContrastLevel::Medium
        );
        assert_eq!(ContrastLevel::from_contrast_level(0.9), ContrastLevel::High);
        assert_eq!(ContrastLevel::from_contrast_level(5.0), ContrastLevel::High);
        assert_eq!(
            ContrastLevel::from_contrast_level(f32::NAN),
            ContrastLevel::Standard
        );

        // Reduced documented floors for low contrast.
        assert_eq!(ContrastLevel::Low.min_text_ratio(), 3.0);
        assert_eq!(ContrastLevel::Low.min_ui_ratio(), 1.5);
        assert_eq!(ContrastLevel::Standard.min_text_ratio(), 4.5);
        assert_eq!(ContrastLevel::High.min_text_ratio(), 7.0);
        assert_eq!(ContrastLevel::Standard.min_ui_ratio(), 3.0);
    }

    #[test]
    fn light_and_dark_surfaces_differ() {
        let light = Md3ColorScheme::default_light();
        let dark = Md3ColorScheme::default_dark();
        assert!(
            relative_luminance(light.surface) > relative_luminance(dark.surface),
            "light surface must be brighter than dark surface"
        );
        assert!(relative_luminance(light.on_surface) < relative_luminance(light.surface));
        assert!(relative_luminance(dark.on_surface) > relative_luminance(dark.surface));
    }

    #[test]
    fn fixed_roles_are_mode_independent() {
        let light = Md3ColorScheme::default_light();
        let dark = Md3ColorScheme::default_dark();
        assert_eq!(light.primary_fixed, dark.primary_fixed);
        assert_eq!(light.on_primary_fixed, dark.on_primary_fixed);
        assert_eq!(light.tertiary_fixed_dim, dark.tertiary_fixed_dim);
    }

    #[test]
    fn seed_hue_drives_primary() {
        let seed = DEFAULT_SEED;
        let scheme = Md3ColorScheme::from_seed(
            seed,
            false,
            ContrastLevel::Standard,
            SchemeVariant::TonalSpot,
        );
        let seed_hue = HctColor::from_color(seed).hue;
        let primary_hue = HctColor::from_color(scheme.primary).hue;
        let delta = (seed_hue - primary_hue)
            .abs()
            .min(360.0 - (seed_hue - primary_hue).abs());
        assert!(delta < 20.0, "seed {seed_hue} vs primary {primary_hue}");
    }

    #[test]
    fn variant_palettes_match_material_color_utilities() {
        let seed = HctColor::from_color(DEFAULT_SEED);
        assert_eq!(SchemeVariant::ALL.len(), 9);

        let hue_close = |actual: f32, expected: f32| {
            let delta = (actual - expected).abs();
            delta.min(360.0 - delta) < 1.0e-3
        };

        // Neutral keeps the upstream near-gray surface family (chroma 2).
        let neutral = SchemeVariant::Neutral.palettes(&seed);
        assert_eq!(neutral.neutral.chroma, 2.0);
        assert_eq!(neutral.neutral_variant.chroma, 2.0);
        assert!(hue_close(neutral.tertiary.hue, seed.hue));

        // Rainbow is fully achromatic in its neutral roles.
        let rainbow = SchemeVariant::Rainbow.palettes(&seed);
        assert_eq!(rainbow.neutral.chroma, 0.0);
        assert_eq!(rainbow.neutral_variant.chroma, 0.0);
        assert_eq!(rainbow.primary.chroma, 48.0);

        // Fruit salad rotates the primary hue away from the seed.
        let fruit_salad = SchemeVariant::FruitSalad.palettes(&seed);
        assert!(hue_close(fruit_salad.primary.hue, seed.hue - 50.0));
        assert!(hue_close(fruit_salad.tertiary.hue, seed.hue));

        // Content preserves the source chroma; Fidelity shares the same
        // neutral family and derives its tertiary from the complement.
        let content = SchemeVariant::Content.palettes(&seed);
        assert_eq!(content.primary.chroma, seed.chroma);
        assert_eq!(content.neutral.chroma, seed.chroma / 8.0);
        let fidelity = SchemeVariant::Fidelity.palettes(&seed);
        assert!(hue_close(fidelity.primary.hue, seed.hue));
        assert_eq!(fidelity.neutral_variant.chroma, seed.chroma / 8.0 + 4.0);
        assert!(!hue_close(fidelity.tertiary.hue, seed.hue + 60.0));

        // Rotated hues follow the Vibrant breakpoints.
        assert_eq!(
            rotated_hue(20.0, &VIBRANT_HUES, &VIBRANT_SECONDARY_ROTATIONS),
            38.0
        );
        assert_eq!(
            rotated_hue(50.0, &VIBRANT_HUES, &VIBRANT_SECONDARY_ROTATIONS),
            65.0
        );
    }
}
