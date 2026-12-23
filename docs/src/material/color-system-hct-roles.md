# Color System, HCT & Roles

Material's colour system derives every role from one seed colour through the HCT colour space. Build a scheme from a seed. Then read the resolved roles for your theme.

## Usage

`HctColor` stores a CAM16 hue in degrees. It also stores a chroma. It stores a CIELAB tone in `0..=100`.

Create a scheme with `Md3ColorScheme::from_seed(seed, is_dark, contrast, variant)`. It combines the HCT and tonal palettes. It also applies a tone plan for the requested appearance.

Read a role with `scheme.color(token)`. You can also use the public fields.

## Options

| Method | Effect |
| --- | --- |
| `HctColor::from_color` | Measures an sRGB colour |
| `to_color` | Resolves back into sRGB |
| `TonalPalette::new(hue, chroma)` | Creates a tonal palette |
| `tone(u8)` | Samples the palette |
| `tone_f32` | Samples the palette |
| `Md3ColorScheme::from_seed(seed, is_dark, contrast, variant)` | Builds a full scheme from a seed |
| `scheme.color(token)` | Reads one resolved role |
| `with_color` | Overrides one role |
| `lerp` | Blends two schemes |
| `surface_tint()` | Falls back to the primary colour |

`to_color` reduces out-of-gamut chroma while preserving tone.

There are nine `SchemeVariant` choices: `TonalSpot`, `Neutral`, `Vibrant`, `Expressive`, `Fidelity`, `Monochrome`, `Content`, `Rainbow`, and `FruitSalad`.

## Behaviour

A scheme resolves 43 roles. They are listed in `SemanticToken::ALL`. They include the primary, secondary, tertiary, and error families. Each family has its `On*` and `*Container` pairs. They include surface plus the five surface-container tiers. They include outline and outline variant, inverse roles, fixed accents, and surface dim/bright.

`Scrim` and `Shadow` are not seed-derived. They are optional per-scheme overrides. They fall back to opaque black.

There is deliberately no `SurfaceTint` role in the enum. `surface_tint()` falls back to the primary colour instead.

### Demo readout

The demo reports the seed's HCT hue, chroma, and tone in a summary readout. It renders five tonal palette ramps. It also renders a curated grid of 23 resolved semantic-role swatches. You can toggle light/dark appearance. You can cycle the four seed swatches. You can cycle scheme variants. You can toggle a primary override pinned to the tertiary colour.

Each seed change rebuilds the `Primary`, `Secondary`, `Tertiary`, `Neutral`, and `Error` ramps. Ramp tones go from 0 to 100 in steps of 10. Palette colours are materialised on the same 8-bit ARGB grid as Flutter. This keeps rendered values stable.

## Limitations

Seed alpha is ignored. Direct per-role overrides are not re-validated against the tone plan.

## Interactive demo

<iframe src="../../demo/material/?sample=material-color-system-hct-roles" title="Color System, HCT & Roles interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-color-system-hct-roles)

## Try it

1. Cycle the seed swatch, scheme variant, and light or dark appearance.
2. Inspect how the tonal palette ramps and resolved role swatches update live.
3. Toggle the primary override. See it pin primary to the tertiary colour.
4. Confirm the override persists across variant, seed, and appearance changes.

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
