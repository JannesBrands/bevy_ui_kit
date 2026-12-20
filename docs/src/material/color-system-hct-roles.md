# Color System, HCT & Roles

Material's colour system derives every role from one seed colour through the HCT colour space. `HctColor` stores a CAM16 hue in degrees, a chroma, and a CIELAB tone in `0..=100`; `HctColor::from_color` measures an sRGB colour and `to_color` resolves back into sRGB, reducing out-of-gamut chroma while preserving tone. `TonalPalette::new(hue, chroma)` exposes `tone(u8)` and `tone_f32` to sample the palette. `Md3ColorScheme::from_seed(seed, is_dark, contrast, variant)` combines those palettes with one of nine `SchemeVariant` choices (`TonalSpot`, `Neutral`, `Vibrant`, `Expressive`, `Fidelity`, `Monochrome`, `Content`, `Rainbow`, and `FruitSalad`) and a tone plan for the requested appearance.

A scheme resolves 43 roles listed in `SemanticToken::ALL`: primary, secondary, tertiary, and error families with their `On*` and `*Container` pairs, surface plus the five surface-container tiers, outline and outline variant, inverse roles, fixed accents, and surface dim/bright. Read them with `scheme.color(token)` or the public fields. `Scrim` and `Shadow` are not seed-derived; they live as optional per-scheme overrides and fall back to opaque black. `surface_tint()` falls back to the primary colour, so there is deliberately no `SurfaceTint` role in the enum. `with_color` overrides one role and `lerp` blends two schemes.

The demo reports the seed's HCT hue, chroma, and tone in a summary readout, renders five tonal palette ramps plus a curated grid of 23 resolved semantic-role swatches, and lets you toggle light/dark appearance, cycle the four seed swatches, cycle scheme variants, and toggle a primary override pinned to the tertiary colour. Each seed change rebuilds the `Primary`, `Secondary`, `Tertiary`, `Neutral`, and `Error` ramps from tones 0 to 100 in steps of 10. Palette colours are materialised on the same 8-bit ARGB grid as Flutter, which keeps rendered values stable. Seed alpha is ignored, and direct per-role overrides are not re-validated against the tone plan.

## Interactive demo

<iframe src="../../demo/material/?sample=material-color-system-hct-roles" title="Color System, HCT & Roles interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-color-system-hct-roles)

## Try it

Cycle the seed swatch, scheme variant, and light or dark appearance, then inspect how the tonal palette ramps and resolved role swatches update live. Toggle the primary override to see it pin primary to the tertiary colour and persist across variant, seed, and appearance changes.

## Minimal example

```rust
use bevy::color::Color;
use bevy_ui_material::foundations::hct::{HctColor, TonalPalette};
use bevy_ui_material::{
    ContrastLevel, Md3ColorScheme, SchemeVariant, SemanticToken,
};

let seed_hct = HctColor::new(210.0, 60.0, 40.0);
let palette = TonalPalette::new(seed_hct.hue, 36.0);
let _swatch = palette.tone(40);

let scheme = Md3ColorScheme::from_seed(
    Color::srgb_u8(0x00, 0x60, 0xAC),
    false,
    ContrastLevel::Standard,
    SchemeVariant::TonalSpot,
);
let _primary = scheme.color(SemanticToken::Primary);
```
