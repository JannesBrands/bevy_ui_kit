# Contrast & Accessible Pairs

Material's contrast tooling measures foreground/background pairs with the WCAG 2.1 relative-luminance formula. Use it to check scheme pairs. Use it to solve a custom foreground tone.

## Options

| Method | Effect |
| --- | --- |
| `relative_luminance(color)` | Returns the linearised luminance |
| `contrast_ratio(first, second)` | Returns a symmetric ratio from `1.0` to `21.0` |
| `tone_contrast_ratio(first_tone, second_tone)` | Compares CIELAB tones directly |
| `ensure_contrast(fg_palette, bg_color, min_ratio, prefer_darker)` | Solves a palette tone at the requested ratio |
`ensure_contrast` biases the search darker or lighter as asked. `Md3ColorScheme::from_seed_with_contrast` and `Md3Theme::contrast_value` accept arbitrary values inside the range below. They interpolate the upstream contrast curves.

| Level | Continuous | Text target | UI target |
| --- | --- | --- | --- |
| `Low` | `-1.0` | `3.0:1` | `1.5:1` |
| `Standard` | `0.0` | `4.5:1` | `3.0:1` |
| `Medium` | `0.5` | `4.5:1` | `3.0:1` |
| `High` | `1.0` | `7.0:1` | `3.0:1` |

The levels are `ContrastLevel::Low`, `Standard`, `Medium`, and `High`.

## Behaviour

Generated schemes enforce a fixed pairing contract. `TEXT_CONTRAST_PAIRS` holds 20 background/foreground role pairs. `UI_CONTRAST_PAIRS` holds surface/outline boundaries.

Material's low-contrast curve intentionally drops some pairs below the AA `4.5:1` floor.

The demo lists every required text and UI pair. Each row shows an `Aa` preview swatch, measured ratio, `PASS`/`LOW` verdict, and target. You can change contrast level, continuous contrast in `0.25` steps, seed, and scheme variant. See why a high-contrast scheme flips container tones. See why low contrast softens `OnSurfaceVariant`.

## Limitations

The guarantees hold for seed-generated schemes. Explicit `with_color` overrides bypass validation. `Md3Theme::with_color_override` bypasses validation too. Hand-picked per-widget colours bypass validation as well. Check those by the host.

## Interactive demo

<iframe src="../../demo/material/?sample=material-contrast-accessible-pairs" title="Contrast & Accessible Pairs interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-contrast-accessible-pairs)

## Try it

1. Cycle through `Low`, `Standard`, `Medium`, and `High` contrast. Or use `Continuous -0.25` and `Continuous +0.25` to nudge the continuous contrast.
2. Compare each pair's measured ratio and `PASS`/`LOW` verdict against its target.
3. Try `Next seed` and `Cycle variant`. See the required text and UI pairs re-measure.

## Minimal example

```rust
use bevy::color::Color;
use bevy_ui_material::foundations::hct::contrast_ratio;
use bevy_ui_material::{
    ContrastLevel, Md3ColorScheme, SchemeVariant, SemanticToken, TEXT_CONTRAST_PAIRS,
};

let scheme = Md3ColorScheme::from_seed(
    Color::srgb_u8(0x38, 0x8E, 0x3C),
    false,
    ContrastLevel::High,
    SchemeVariant::TonalSpot,
);
let (background, foreground) = TEXT_CONTRAST_PAIRS[0];
let ratio = contrast_ratio(scheme.color(background), scheme.color(foreground));
assert!(ratio >= ContrastLevel::High.min_text_ratio());
```
