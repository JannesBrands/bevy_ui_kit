//! Shared-code regression tests for the material-assets handoff
//! (F21 / S09-1): `download`, `share`, and `upload` must resolve
//! through the canonical `MATERIAL_SYMBOL_GLYPHS` table — as named
//! variants, via `Custom(name)` (the menu path), and in the default
//! icon registry.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::material_symbol_glyph;

// Codepoints verified against `assets/fonts/MaterialSymbolsRounded.ttf`
// (cmap format 12) and the button icon table in `buttons/surface.rs`.
const DOWNLOAD_SHARE_UPLOAD: [(Md3IconId, &str); 3] = [
    (Md3IconId::Download, "\u{F090}"),
    (Md3IconId::Share, "\u{E80D}"),
    (Md3IconId::Upload, "\u{F09B}"),
];

#[test]
fn named_download_share_upload_round_trip_and_resolve() {
    for (icon, expected) in DOWNLOAD_SHARE_UPLOAD {
        // NAMED_ICONS consistency: name <-> From<&str> <-> From<String>.
        assert_eq!(
            Md3IconId::from(icon.name()),
            icon,
            "from(name) for {icon:?}"
        );
        assert_eq!(
            Md3IconId::from(icon.name().to_owned()),
            icon,
            "from(String name) for {icon:?}"
        );
        assert!(icon.is_builtin(), "{icon:?} must be builtin");
        // Named glyph resolution (not the U+2022 bullet fallback).
        assert_eq!(
            material_symbol_glyph(&icon),
            expected,
            "{icon:?} must resolve to {expected:?}"
        );
        // Custom-name path (menu path) resolves by the same name.
        assert_eq!(
            material_symbol_glyph(&Md3IconId::custom(icon.name())),
            expected,
            "Custom({:?}) must resolve like {icon:?}",
            icon.name()
        );
    }
}

#[cfg(feature = "default-assets")]
#[test]
fn default_registry_resolves_download_share_upload() {
    use bevy_ui_material::core::assets::{Md3IconRegistry, Md3IconResolution};
    let registry = Md3IconRegistry::with_default_assets();
    for (icon, expected) in DOWNLOAD_SHARE_UPLOAD {
        match registry.resolve(&icon) {
            Md3IconResolution::Glyph(glyph) => {
                let codepoint = expected.chars().next().expect("expected glyph char");
                assert_eq!(
                    *glyph,
                    bevy_ui_material::Md3IconGlyph::Font(codepoint),
                    "{icon:?} registry glyph must be {expected:?}"
                );
            }
            other => panic!("{icon:?} must resolve to a glyph, got {other:?}"),
        }
    }
}
