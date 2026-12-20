use bevy::color::Color;

use bevy_ui_material::foundations::hct::contrast_ratio;

use bevy_ui_material::{
    ContrastLevel, Md3ColorScheme, SchemeVariant, SemanticToken, TEXT_CONTRAST_PAIRS,
    UI_CONTRAST_PAIRS,
};

#[test]
fn wcag_contrast_holds_for_extreme_seeds() {
    let seeds = [
        ("black", Color::BLACK),
        ("white", Color::WHITE),
        ("neon-magenta", Color::srgb(1.0, 0.0, 1.0)),
        ("mid-gray", Color::srgb(0.5, 0.5, 0.5)),
        ("default-green", Color::srgb(0.22, 0.56, 0.24)),
    ];

    for (name, seed) in seeds {
        for is_dark in [false, true] {
            for contrast in ContrastLevel::ALL {
                let scheme =
                    Md3ColorScheme::from_seed(seed, is_dark, contrast, SchemeVariant::TonalSpot);

                assert_eq!(SemanticToken::ALL.len(), 43);
                for token in SemanticToken::ALL {
                    let color = scheme.color(token).to_srgba();
                    for channel in [color.red, color.green, color.blue] {
                        assert!(
                            (0.0..=1.0).contains(&channel),
                            "{name} dark={is_dark} {contrast:?} {token:?} = {channel}"
                        );
                    }
                    assert!(
                        (color.alpha - 1.0).abs() < 1.0e-6,
                        "{name} {token:?} alpha = {}",
                        color.alpha
                    );
                }

                let text_target = contrast.min_text_ratio();
                for (background, foreground) in TEXT_CONTRAST_PAIRS {
                    let ratio = contrast_ratio(scheme.color(background), scheme.color(foreground));
                    assert!(
                        ratio >= text_target,
                        "{name} dark={is_dark} {contrast:?}: {background:?}/{foreground:?} = {ratio}"
                    );
                }

                let ui_target = contrast.min_ui_ratio();
                for (background, foreground) in UI_CONTRAST_PAIRS {
                    let ratio = contrast_ratio(scheme.color(background), scheme.color(foreground));
                    assert!(
                        ratio >= ui_target,
                        "{name} dark={is_dark} {contrast:?}: {background:?}/{foreground:?} = {ratio}"
                    );
                }
            }
        }
    }
}

#[test]
fn dark_high_contrast_roles_match_upstream_8bit_argb() {
    // `material_color_utilities` 0.13.0 for `SchemeTonalSpot(Hct(0xff388e3c),
    // isDark: true, contrastLevel: 1.0)`. The scheme is materialised through
    // `Hct.toInt()`, so every role is an opaque 8-bit ARGB value.
    let scheme = Md3ColorScheme::from_seed(
        Color::srgb_u8(0x38, 0x8E, 0x3C),
        true,
        ContrastLevel::High,
        SchemeVariant::TonalSpot,
    );
    let bytes = |token: SemanticToken| {
        let srgb = scheme.color(token).to_srgba();
        [
            (srgb.red * 255.0).round() as u8,
            (srgb.green * 255.0).round() as u8,
            (srgb.blue * 255.0).round() as u8,
        ]
    };

    let expected: [(SemanticToken, [u8; 3]); 20] = [
        (SemanticToken::Surface, [0x10, 0x14, 0x0f]),
        (SemanticToken::SurfaceDim, [0x10, 0x14, 0x0f]),
        (SemanticToken::SurfaceBright, [0x4d, 0x51, 0x4b]),
        (SemanticToken::SurfaceContainerLowest, [0x00, 0x00, 0x00]),
        (SemanticToken::SurfaceContainerLow, [0x1d, 0x21, 0x1b]),
        (SemanticToken::SurfaceContainer, [0x2d, 0x32, 0x2c]),
        (SemanticToken::SurfaceContainerHigh, [0x38, 0x3d, 0x36]),
        (SemanticToken::SurfaceContainerHighest, [0x44, 0x48, 0x41]),
        (SemanticToken::Primary, [0xc9, 0xfe, 0xc1]),
        (SemanticToken::PrimaryContainer, [0x9d, 0xcf, 0x96]),
        (SemanticToken::Secondary, [0xe3, 0xf5, 0xdc]),
        (SemanticToken::SecondaryContainer, [0xb6, 0xc8, 0xaf]),
        (SemanticToken::Tertiary, [0xc9, 0xf8, 0xfe]),
        (SemanticToken::TertiaryContainer, [0x9d, 0xcb, 0xd0]),
        (SemanticToken::OnSurface, [0xff, 0xff, 0xff]),
        (SemanticToken::OnSurfaceVariant, [0xff, 0xff, 0xff]),
        (SemanticToken::Outline, [0xec, 0xf2, 0xe6]),
        (SemanticToken::OutlineVariant, [0xbe, 0xc5, 0xb9]),
        (SemanticToken::InverseSurface, [0xe0, 0xe4, 0xdb]),
        (SemanticToken::InversePrimary, [0x25, 0x51, 0x25]),
    ];

    for (token, rgb) in expected {
        assert_eq!(bytes(token), rgb, "{token:?}");
    }

    // The three roles whose unquantised HCT floats previously drifted one
    // 8-bit step inside Bevy's colour pipeline.
    assert_eq!(bytes(SemanticToken::Surface)[1], 0x14);
    assert_eq!(bytes(SemanticToken::PrimaryContainer), [0x9d, 0xcf, 0x96]);
    assert_eq!(bytes(SemanticToken::Secondary), [0xe3, 0xf5, 0xdc]);
}

#[test]
fn standard_schemes_land_on_the_reference_capture_pixels() {
    // The desktop reference captures (`flutter_{light,dark}_desktop.png`) are
    // rendered from `material_color_utilities` 0.13.0 for
    // `SchemeTonalSpot(Hct(0xff388e3c), isDark, contrastLevel: 0.0)`. These are
    // the exact flat colours measured in the PNGs, so the container ladder and
    // the accent families cannot drift without the capture diverging.
    let bytes = |scheme: Md3ColorScheme, token: SemanticToken| {
        let srgb = scheme.color(token).to_srgba();
        [
            (srgb.red * 255.0).round() as u8,
            (srgb.green * 255.0).round() as u8,
            (srgb.blue * 255.0).round() as u8,
        ]
    };
    let seed = Color::srgb_u8(0x38, 0x8E, 0x3C);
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

    let expected_light: [(SemanticToken, [u8; 3]); 14] = [
        (SemanticToken::Surface, [247, 251, 241]),
        (SemanticToken::SurfaceContainerLow, [241, 245, 235]),
        (SemanticToken::SurfaceContainer, [236, 239, 230]),
        (SemanticToken::SurfaceContainerHigh, [230, 233, 224]),
        (SemanticToken::SurfaceContainerHighest, [224, 228, 219]),
        (SemanticToken::Primary, [59, 105, 57]),
        (SemanticToken::PrimaryContainer, [188, 240, 180]),
        (SemanticToken::SecondaryContainer, [213, 232, 206]),
        (SemanticToken::TertiaryContainer, [188, 235, 240]),
        (SemanticToken::OnSurface, [25, 29, 23]),
        (SemanticToken::OnSurfaceVariant, [66, 73, 64]),
        (SemanticToken::Outline, [114, 121, 111]),
        (SemanticToken::OutlineVariant, [194, 201, 189]),
        (SemanticToken::InverseSurface, [45, 50, 44]),
    ];
    let expected_dark: [(SemanticToken, [u8; 3]); 14] = [
        (SemanticToken::Surface, [16, 20, 15]),
        (SemanticToken::SurfaceContainerLow, [25, 29, 23]),
        (SemanticToken::SurfaceContainer, [29, 33, 27]),
        (SemanticToken::SurfaceContainerHigh, [39, 43, 37]),
        (SemanticToken::SurfaceContainerHighest, [50, 54, 48]),
        (SemanticToken::Primary, [161, 211, 154]),
        (SemanticToken::PrimaryContainer, [36, 80, 36]),
        (SemanticToken::Secondary, [186, 204, 179]),
        (SemanticToken::Tertiary, [160, 207, 212]),
        (SemanticToken::OnSurface, [224, 228, 219]),
        (SemanticToken::OnSurfaceVariant, [194, 201, 189]),
        (SemanticToken::Outline, [140, 147, 136]),
        (SemanticToken::OutlineVariant, [66, 73, 64]),
        (SemanticToken::InversePrimary, [59, 105, 57]),
    ];

    for (token, rgb) in expected_light {
        assert_eq!(bytes(light, token), rgb, "light {token:?}");
    }
    for (token, rgb) in expected_dark {
        assert_eq!(bytes(dark, token), rgb, "dark {token:?}");
    }
}

#[test]
fn every_role_snaps_to_the_upstream_8bit_grid() {
    // Flutter's `ColorScheme` stores 8-bit ARGB. The scheme must never leak
    // sub-8-bit HCT precision into render-space colour management.
    for variant in SchemeVariant::ALL {
        for is_dark in [false, true] {
            for contrast in ContrastLevel::ALL {
                let scheme = Md3ColorScheme::from_seed(
                    Color::srgb_u8(0x38, 0x8E, 0x3C),
                    is_dark,
                    contrast,
                    variant,
                );
                for token in SemanticToken::ALL {
                    let srgb = scheme.color(token).to_srgba();
                    for channel in [srgb.red, srgb.green, srgb.blue] {
                        let scaled = channel * 255.0;
                        assert!(
                            (scaled - scaled.round()).abs() < 1.0e-4,
                            "{variant:?} dark={is_dark} {contrast:?} {token:?}: {scaled}"
                        );
                    }
                }
            }
        }
    }
}
