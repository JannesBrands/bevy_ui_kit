//! Flutter's fixed baseline scheme: the unset-inputs default matches the
//! `_colorSchemeLightM3` / `_colorSchemeDarkM3` constants role by role,
//! and any explicit generation input switches to seed generation.

use bevy::color::Color;

use bevy_ui_material::{
    ContrastLevel, Md3ColorScheme, Md3SchemeCache, Md3Theme, SchemeVariant, SemanticToken,
    ThemeMode,
};

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "the 45-row Flutter baseline token table is data, not logic"
)]
fn default_schemes_match_flutter_baseline_tokens_exactly() {
    // `_colorSchemeLightM3` / `_colorSchemeDarkM3`
    // (`theme_data.dart:3380-3486`): every resolved role of the default
    // schemes, light and dark, is the fixed constant — including the
    // roles seed generation resolves differently (primary `#6750A4`
    // here vs `#65558F` generated).
    const fn rgb(red: u8, green: u8, blue: u8) -> Color {
        Color::srgb_u8(red, green, blue)
    }
    let baseline: [(SemanticToken, Color, Color); 45] = [
        (
            SemanticToken::Primary,
            rgb(0x67, 0x50, 0xA4),
            rgb(0xD0, 0xBC, 0xFF),
        ),
        (
            SemanticToken::OnPrimary,
            rgb(0xFF, 0xFF, 0xFF),
            rgb(0x38, 0x1E, 0x72),
        ),
        (
            SemanticToken::PrimaryContainer,
            rgb(0xEA, 0xDD, 0xFF),
            rgb(0x4F, 0x37, 0x8B),
        ),
        (
            SemanticToken::OnPrimaryContainer,
            rgb(0x4F, 0x37, 0x8B),
            rgb(0xEA, 0xDD, 0xFF),
        ),
        (
            SemanticToken::Secondary,
            rgb(0x62, 0x5B, 0x71),
            rgb(0xCC, 0xC2, 0xDC),
        ),
        (
            SemanticToken::OnSecondary,
            rgb(0xFF, 0xFF, 0xFF),
            rgb(0x33, 0x2D, 0x41),
        ),
        (
            SemanticToken::SecondaryContainer,
            rgb(0xE8, 0xDE, 0xF8),
            rgb(0x4A, 0x44, 0x58),
        ),
        (
            SemanticToken::OnSecondaryContainer,
            rgb(0x4A, 0x44, 0x58),
            rgb(0xE8, 0xDE, 0xF8),
        ),
        (
            SemanticToken::Tertiary,
            rgb(0x7D, 0x52, 0x60),
            rgb(0xEF, 0xB8, 0xC8),
        ),
        (
            SemanticToken::OnTertiary,
            rgb(0xFF, 0xFF, 0xFF),
            rgb(0x49, 0x25, 0x32),
        ),
        (
            SemanticToken::TertiaryContainer,
            rgb(0xFF, 0xD8, 0xE4),
            rgb(0x63, 0x3B, 0x48),
        ),
        (
            SemanticToken::OnTertiaryContainer,
            rgb(0x63, 0x3B, 0x48),
            rgb(0xFF, 0xD8, 0xE4),
        ),
        (
            SemanticToken::Error,
            rgb(0xB3, 0x26, 0x1E),
            rgb(0xF2, 0xB8, 0xB5),
        ),
        (
            SemanticToken::OnError,
            rgb(0xFF, 0xFF, 0xFF),
            rgb(0x60, 0x14, 0x10),
        ),
        (
            SemanticToken::ErrorContainer,
            rgb(0xF9, 0xDE, 0xDC),
            rgb(0x8C, 0x1D, 0x18),
        ),
        (
            SemanticToken::OnErrorContainer,
            rgb(0x8C, 0x1D, 0x18),
            rgb(0xF9, 0xDE, 0xDC),
        ),
        (
            SemanticToken::Surface,
            rgb(0xFE, 0xF7, 0xFF),
            rgb(0x14, 0x12, 0x18),
        ),
        (
            SemanticToken::OnSurface,
            rgb(0x1D, 0x1B, 0x20),
            rgb(0xE6, 0xE0, 0xE9),
        ),
        (
            SemanticToken::OnSurfaceVariant,
            rgb(0x49, 0x45, 0x4F),
            rgb(0xCA, 0xC4, 0xD0),
        ),
        (
            SemanticToken::SurfaceContainerLowest,
            rgb(0xFF, 0xFF, 0xFF),
            rgb(0x0F, 0x0D, 0x13),
        ),
        (
            SemanticToken::SurfaceContainerLow,
            rgb(0xF7, 0xF2, 0xFA),
            rgb(0x1D, 0x1B, 0x20),
        ),
        (
            SemanticToken::SurfaceContainer,
            rgb(0xF3, 0xED, 0xF7),
            rgb(0x21, 0x1F, 0x26),
        ),
        (
            SemanticToken::SurfaceContainerHigh,
            rgb(0xEC, 0xE6, 0xF0),
            rgb(0x2B, 0x29, 0x30),
        ),
        (
            SemanticToken::SurfaceContainerHighest,
            rgb(0xE6, 0xE0, 0xE9),
            rgb(0x36, 0x34, 0x3B),
        ),
        (
            SemanticToken::Outline,
            rgb(0x79, 0x74, 0x7E),
            rgb(0x93, 0x8F, 0x99),
        ),
        (
            SemanticToken::OutlineVariant,
            rgb(0xCA, 0xC4, 0xD0),
            rgb(0x49, 0x45, 0x4F),
        ),
        (
            SemanticToken::InverseSurface,
            rgb(0x32, 0x2F, 0x35),
            rgb(0xE6, 0xE0, 0xE9),
        ),
        (
            SemanticToken::InverseOnSurface,
            rgb(0xF5, 0xEF, 0xF7),
            rgb(0x32, 0x2F, 0x35),
        ),
        (
            SemanticToken::InversePrimary,
            rgb(0xD0, 0xBC, 0xFF),
            rgb(0x67, 0x50, 0xA4),
        ),
        (
            SemanticToken::PrimaryFixed,
            rgb(0xEA, 0xDD, 0xFF),
            rgb(0xEA, 0xDD, 0xFF),
        ),
        (
            SemanticToken::PrimaryFixedDim,
            rgb(0xD0, 0xBC, 0xFF),
            rgb(0xD0, 0xBC, 0xFF),
        ),
        (
            SemanticToken::OnPrimaryFixed,
            rgb(0x21, 0x00, 0x5D),
            rgb(0x21, 0x00, 0x5D),
        ),
        (
            SemanticToken::OnPrimaryFixedVariant,
            rgb(0x4F, 0x37, 0x8B),
            rgb(0x4F, 0x37, 0x8B),
        ),
        (
            SemanticToken::SecondaryFixed,
            rgb(0xE8, 0xDE, 0xF8),
            rgb(0xE8, 0xDE, 0xF8),
        ),
        (
            SemanticToken::SecondaryFixedDim,
            rgb(0xCC, 0xC2, 0xDC),
            rgb(0xCC, 0xC2, 0xDC),
        ),
        (
            SemanticToken::OnSecondaryFixed,
            rgb(0x1D, 0x19, 0x2B),
            rgb(0x1D, 0x19, 0x2B),
        ),
        (
            SemanticToken::OnSecondaryFixedVariant,
            rgb(0x4A, 0x44, 0x58),
            rgb(0x4A, 0x44, 0x58),
        ),
        (
            SemanticToken::TertiaryFixed,
            rgb(0xFF, 0xD8, 0xE4),
            rgb(0xFF, 0xD8, 0xE4),
        ),
        (
            SemanticToken::TertiaryFixedDim,
            rgb(0xEF, 0xB8, 0xC8),
            rgb(0xEF, 0xB8, 0xC8),
        ),
        (
            SemanticToken::OnTertiaryFixed,
            rgb(0x31, 0x11, 0x1D),
            rgb(0x31, 0x11, 0x1D),
        ),
        (
            SemanticToken::OnTertiaryFixedVariant,
            rgb(0x63, 0x3B, 0x48),
            rgb(0x63, 0x3B, 0x48),
        ),
        (
            SemanticToken::SurfaceDim,
            rgb(0xDE, 0xD8, 0xE1),
            rgb(0x14, 0x12, 0x18),
        ),
        (
            SemanticToken::SurfaceBright,
            rgb(0xFE, 0xF7, 0xFF),
            rgb(0x3B, 0x38, 0x3E),
        ),
        // Shadow/scrim resolve through the optional-role fallback
        // (`Color::BLACK`), matching Flutter's opaque-black values.
        (SemanticToken::Shadow, Color::BLACK, Color::BLACK),
        (SemanticToken::Scrim, Color::BLACK, Color::BLACK),
    ];

    let light = Md3ColorScheme::default_light();
    let dark = Md3ColorScheme::default_dark();
    assert!(!light.is_dark);
    assert!(dark.is_dark);
    for (token, expected_light, expected_dark) in baseline {
        assert_eq!(light.color(token), expected_light, "light {token:?}");
        assert_eq!(dark.color(token), expected_dark, "dark {token:?}");
    }
    // The surface tint resolves to the baseline primaries.
    assert_eq!(light.surface_tint(), rgb(0x67, 0x50, 0xA4));
    assert_eq!(dark.surface_tint(), rgb(0xD0, 0xBC, 0xFF));

    // The default theme follows the same constants per appearance.
    let light_theme = Md3Theme::default().with_mode(ThemeMode::Light);
    let dark_theme = Md3Theme::default().with_mode(ThemeMode::Dark);
    assert_eq!(light_theme.color_scheme(), light);
    assert_eq!(dark_theme.color_scheme(), dark);
}

#[test]
fn explicit_generation_inputs_generate_from_the_seed() {
    // Any explicit generation input — seed, variant, preset contrast,
    // or continuous contrast — switches from the baseline constants to
    // generation, from the baseline seed when no seed was set.
    let baseline_seed = Color::srgb_u8(0x67, 0x50, 0xA4);
    let generated_light = Md3ColorScheme::from_seed(
        baseline_seed,
        false,
        ContrastLevel::Standard,
        SchemeVariant::TonalSpot,
    );
    assert_ne!(generated_light, Md3ColorScheme::default_light());

    // An explicitly set baseline seed generates (primary `#65558F`).
    let seeded = Md3Theme::default()
        .with_mode(ThemeMode::Light)
        .with_seed_color(baseline_seed);
    assert!(!seeded.uses_baseline_scheme());
    assert_eq!(seeded.color_scheme(), generated_light);
    assert_eq!(
        seeded.color_scheme().primary,
        Color::srgb_u8(0x65, 0x55, 0x8F)
    );

    // Clearing the seed returns to the baseline constants.
    let mut cleared = seeded.clone();
    cleared.clear_seed_color();
    assert_eq!(cleared.color_scheme(), Md3ColorScheme::default_light());

    // Explicit variant / contrast alone generate from the baseline seed.
    let variant_only = Md3Theme::default()
        .with_mode(ThemeMode::Light)
        .with_variant(SchemeVariant::TonalSpot);
    assert_eq!(variant_only.color_scheme(), generated_light);
    assert_eq!(
        Md3Theme::default()
            .with_mode(ThemeMode::Light)
            .with_variant(SchemeVariant::Vibrant)
            .color_scheme(),
        Md3ColorScheme::from_seed(
            baseline_seed,
            false,
            ContrastLevel::Standard,
            SchemeVariant::Vibrant,
        )
    );
    let mut contrast_only = Md3Theme::default().with_mode(ThemeMode::Light);
    contrast_only.set_contrast(ContrastLevel::Standard);
    assert_eq!(contrast_only.color_scheme(), generated_light);
    assert_eq!(
        Md3Theme::default()
            .with_mode(ThemeMode::Light)
            .with_contrast_value(Some(0.0))
            .color_scheme(),
        generated_light
    );

    // Direct field writes count as explicit too.
    let mut direct = Md3Theme::default().with_mode(ThemeMode::Light);
    direct.seed_color = Some(baseline_seed);
    assert_eq!(direct.color_scheme(), generated_light);

    // The scheme cache must not serve the baseline scheme for an
    // explicitly seeded theme (or vice versa): the effective inputs
    // coincide, only the baseline selection differs.
    let mut cache = Md3SchemeCache::new();
    let baseline_theme = Md3Theme::default().with_mode(ThemeMode::Light);
    assert_eq!(
        cache.scheme(&baseline_theme),
        Md3ColorScheme::default_light()
    );
    assert_eq!(cache.scheme(&seeded), generated_light);
    assert_eq!(
        cache.scheme(&baseline_theme),
        Md3ColorScheme::default_light()
    );
    assert_eq!(cache.scheme(&seeded), generated_light);
}
