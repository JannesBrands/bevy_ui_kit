# Contrast & Accessible Pairs

Material's contrast tooling measures foreground/background pairs with the WCAG 2.1 relative-luminance formula. `relative_luminance(color)` returns the linearised luminance, `contrast_ratio(first, second)` returns the symmetric ratio between `1.0` and `21.0`, and `tone_contrast_ratio(first_tone, second_tone)` compares CIELAB tones directly. When a custom foreground is needed, `ensure_contrast(fg_palette, bg_color, min_ratio, prefer_darker)` solves a palette tone that reaches the requested ratio, biasing the search darker or lighter as asked.

Generated schemes enforce a fixed pairing contract through `TEXT_CONTRAST_PAIRS` (20 background/foreground role pairs) and `UI_CONTRAST_PAIRS` (surface/outline boundaries). `ContrastLevel::Low`, `Standard`, `Medium`, and `High` map to continuous levels `-1.0`, `0.0`, `0.5`, and `1.0`; text targets are `3.0:1`, `4.5:1`, `4.5:1`, and `7.0:1`, while UI boundaries target `1.5:1`, `3.0:1`, `3.0:1`, and `3.0:1`. `Md3ColorScheme::from_seed_with_contrast` and `Md3Theme::contrast_value` accept arbitrary values inside that range, interpolating the upstream contrast curves. Material's low-contrast curve intentionally drops some pairs below the AA 4.5:1 floor.

The demo lists every required text and UI pair with an `Aa` preview swatch, measured ratio, `PASS`/`LOW` verdict, and target, and lets you change contrast level, continuous contrast in `0.25` steps, seed, and scheme variant. Use it to see why a high-contrast scheme flips container tones or why low contrast softens `OnSurfaceVariant`. The guarantees hold for seed-generated schemes; explicit `with_color` overrides, `Md3Theme::with_color_override`, and hand-picked per-widget colours bypass validation and should be checked by the host.

## Interactive demo

<iframe src="../../demo/material/?sample=material-contrast-accessible-pairs" title="Contrast & Accessible Pairs interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-contrast-accessible-pairs)

## Try it

Cycle through `Low`, `Standard`, `Medium`, and `High` contrast, or use the `Continuous -0.25` and `Continuous +0.25` buttons to nudge the continuous contrast. Compare each pair's measured ratio and `PASS`/`LOW` verdict against its target, and try `Next seed` and `Cycle variant` to see the required text and UI pairs re-measure.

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
