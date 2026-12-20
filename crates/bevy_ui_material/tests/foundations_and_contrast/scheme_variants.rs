use bevy::color::{Color, Mix};

use bevy_ui_material::foundations::elevation::{apply_surface_tint, surface_tint_opacity_at_dp};

use bevy_ui_material::{
    ContrastLevel, ElevationLevel, Md3ColorScheme, SchemeVariant, SemanticToken,
};

#[test]
#[allow(clippy::too_many_lines)]
fn dynamic_scheme_variant_palettes_match_material_color_utilities() {
    let seed = Color::srgb_u8(0x38, 0x8E, 0x3C);
    let channels = |color: Color| {
        let srgb = color.to_srgba();
        [
            (srgb.red * 255.0).round() as i32,
            (srgb.green * 255.0).round() as i32,
            (srgb.blue * 255.0).round() as i32,
        ]
    };
    let close = |actual: Color, expected: [u8; 3], tolerance: i32, label: &str| {
        let actual = channels(actual);
        for (index, (got, want)) in actual.iter().zip(expected).enumerate() {
            let want = i32::from(want);
            assert!(
                (*got - want).abs() <= tolerance,
                "{label} channel {index}: {got} vs {want} ({actual:?})"
            );
        }
    };

    // Upstream `Spec2021`, seed #388E3C, light appearance, contrast 0.0:
    // (variant, primary, surface, tertiary) as 8-bit sRGB. Monochrome's
    // primary T0 and tertiary T25 tone overrides are part of its entry.
    let expected: [(SchemeVariant, [u8; 3], [u8; 3], [u8; 3]); 9] = [
        (
            SchemeVariant::TonalSpot,
            [59, 105, 57],
            [247, 251, 241],
            [56, 101, 106],
        ),
        (
            SchemeVariant::Neutral,
            [86, 97, 83],
            [251, 249, 246],
            [82, 99, 79],
        ),
        (
            SchemeVariant::Vibrant,
            [0, 110, 27],
            [243, 252, 236],
            [37, 105, 88],
        ),
        (
            SchemeVariant::Expressive,
            [148, 72, 63],
            [243, 252, 242],
            [27, 105, 100],
        ),
        (
            SchemeVariant::Fidelity,
            [11, 107, 29],
            [246, 251, 240],
            [157, 54, 95],
        ),
        (
            SchemeVariant::Content,
            [11, 107, 29],
            [246, 251, 240],
            [0, 97, 149],
        ),
        (
            SchemeVariant::Rainbow,
            [39, 108, 43],
            [249, 249, 249],
            [56, 101, 106],
        ),
        (
            SchemeVariant::FruitSalad,
            [112, 93, 0],
            [243, 252, 236],
            [59, 105, 57],
        ),
        (
            SchemeVariant::Monochrome,
            [0, 0, 0],
            [249, 249, 249],
            [59, 59, 59],
        ),
    ];
    for (variant, primary, surface, tertiary) in expected {
        let scheme = Md3ColorScheme::from_seed(seed, false, ContrastLevel::Standard, variant);
        // The solver is the upstream `Spec2021` port; a few 8-bit steps are
        // tolerated for `f32` tone-plan rounding while a wrong hue or
        // palette is far outside these bounds.
        close(scheme.primary, primary, 3, &format!("{variant:?} primary"));
        close(scheme.surface, surface, 3, &format!("{variant:?} surface"));
        close(
            scheme.tertiary,
            tertiary,
            5,
            &format!("{variant:?} tertiary"),
        );
    }

    // The scheme records the appearance it was generated for and exposes the
    // M3 surface-tint role (primary by default).
    let light = Md3ColorScheme::from_seed(
        seed,
        false,
        ContrastLevel::Standard,
        SchemeVariant::TonalSpot,
    );
    let dark = Md3ColorScheme::from_seed(
        seed,
        true,
        ContrastLevel::Standard,
        SchemeVariant::TonalSpot,
    );
    assert!(!light.is_dark);
    assert!(dark.is_dark);
    assert_eq!(light.surface_tint(), light.primary);
    assert_eq!(dark.surface_tint(), dark.primary);
}

#[test]
fn monochrome_and_fidelity_roles_follow_spec2021_overrides() {
    // Upstream `Spec2021` (`ColorSpec2021` in `material-colors` 0.5),
    // seed #388E3C, standard contrast. Monochrome overrides primary
    // (T0 light / T100 dark), tertiary (T25 / T90), and the light
    // on-error-container tone (T10); Content/Fidelity derive their
    // containers per family, while error keeps the standard tones.
    let seed = Color::srgb_u8(0x38, 0x8E, 0x3C);
    let bytes = |scheme: &Md3ColorScheme, token: SemanticToken| {
        let srgb = scheme.color(token).to_srgba();
        [
            (srgb.red * 255.0).round() as u8,
            (srgb.green * 255.0).round() as u8,
            (srgb.blue * 255.0).round() as u8,
        ]
    };

    let mono_light = Md3ColorScheme::from_seed(
        seed,
        false,
        ContrastLevel::Standard,
        SchemeVariant::Monochrome,
    );
    assert_eq!(bytes(&mono_light, SemanticToken::Primary), [0, 0, 0]);
    assert_eq!(bytes(&mono_light, SemanticToken::Tertiary), [59, 59, 59]);
    assert_eq!(
        bytes(&mono_light, SemanticToken::OnErrorContainer),
        [65, 0, 2]
    );
    let mono_dark = Md3ColorScheme::from_seed(
        seed,
        true,
        ContrastLevel::Standard,
        SchemeVariant::Monochrome,
    );
    assert_eq!(bytes(&mono_dark, SemanticToken::Primary), [255, 255, 255]);
    assert_eq!(bytes(&mono_dark, SemanticToken::Tertiary), [226, 226, 226]);

    // Fidelity/Content containers are per family (secondary walks to its
    // best-chroma tone, tertiary uses the palette tone at the seed tone),
    // and their error families match TonalSpot exactly.
    let tonal_spot_light = Md3ColorScheme::from_seed(
        seed,
        false,
        ContrastLevel::Standard,
        SchemeVariant::TonalSpot,
    );
    for variant in [SchemeVariant::Fidelity, SchemeVariant::Content] {
        let scheme = Md3ColorScheme::from_seed(seed, false, ContrastLevel::Standard, variant);
        assert_eq!(
            bytes(&scheme, SemanticToken::SecondaryContainer),
            [199, 237, 191],
            "{variant:?} secondary container"
        );
        for token in [
            SemanticToken::Error,
            SemanticToken::OnError,
            SemanticToken::ErrorContainer,
            SemanticToken::OnErrorContainer,
        ] {
            assert_eq!(
                scheme.color(token),
                tonal_spot_light.color(token),
                "{variant:?} {token:?}"
            );
        }
    }
    let fidelity_light = Md3ColorScheme::from_seed(
        seed,
        false,
        ContrastLevel::Standard,
        SchemeVariant::Fidelity,
    );
    assert_eq!(
        bytes(&fidelity_light, SemanticToken::TertiaryContainer),
        [188, 79, 119]
    );
    let content_light =
        Md3ColorScheme::from_seed(seed, false, ContrastLevel::Standard, SchemeVariant::Content);
    assert_eq!(
        bytes(&content_light, SemanticToken::TertiaryContainer),
        [0, 122, 187]
    );
}

#[test]
fn surface_tint_overlay_follows_the_m3_elevation_table() {
    assert_eq!(ElevationLevel::Level0.surface_tint_opacity(), 0.0);
    assert_eq!(ElevationLevel::Level1.surface_tint_opacity(), 0.05);
    assert_eq!(ElevationLevel::Level2.surface_tint_opacity(), 0.08);
    assert_eq!(ElevationLevel::Level3.surface_tint_opacity(), 0.11);
    assert_eq!(ElevationLevel::Level4.surface_tint_opacity(), 0.12);
    assert_eq!(ElevationLevel::Level5.surface_tint_opacity(), 0.14);

    assert_eq!(surface_tint_opacity_at_dp(-1.0), 0.0);
    assert_eq!(surface_tint_opacity_at_dp(f32::NAN), 0.0);
    assert!((surface_tint_opacity_at_dp(2.0) - 0.065).abs() < 1.0e-6);
    assert_eq!(surface_tint_opacity_at_dp(99.0), 0.14);

    let surface = Color::srgb_u8(0xF0, 0xF0, 0xF0);
    let tint = Color::srgb_u8(0x38, 0x8E, 0x3C);
    assert_eq!(apply_surface_tint(surface, None, 3.0), surface);
    assert_eq!(apply_surface_tint(surface, Some(Color::NONE), 3.0), surface);
    assert_eq!(apply_surface_tint(surface, Some(tint), 0.0), surface);
    // Source-over reproduces the opaque mix up to float-associativity.
    let blended = apply_surface_tint(surface, Some(tint), 3.0).to_srgba();
    let mixed = surface.mix(&tint, 0.08).to_srgba();
    assert!((blended.red - mixed.red).abs() < 1.0e-6);
    assert!((blended.green - mixed.green).abs() < 1.0e-6);
    assert!((blended.blue - mixed.blue).abs() < 1.0e-6);
    assert_eq!(blended.alpha, mixed.alpha);
}

#[test]
fn state_layer_accepts_an_explicit_tint_override() {
    use bevy_ui_material::effects::Md3StateLayerFade;

    let tint = Color::srgb(0.2, 0.4, 0.8);
    let fade = Md3StateLayerFade::default().with_tint(tint);
    assert_eq!(fade.tint, Some(tint));
    assert_eq!(Md3StateLayerFade::settled(0.1).tint, None);
}
