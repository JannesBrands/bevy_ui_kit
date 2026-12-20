# Custom Typography & Text Scale

`Md3TextTheme` mirrors Flutter's `TextTheme` as fifteen optional slots keyed by the baseline `TypeScaleToken` values. Each slot holds a sparse `PartialTypeStyle` patch rather than a complete style: `size_sp`, `line_height_sp`, `tracking_sp`, `weight`, `font_role`, `font_family`, `font_family_fallback`, and `italic` are all optional, so unset fields inherit from the next layer down. `PartialTypeStyle::merge_over` composes patches field-wise, `Md3TextTheme::resolved_style` applies a slot over the token defaults, and `Md3TextThemeApply` provides multiplicative and additive adjustments. Attach a theme through `Md3Theme::text_theme` or `primary_text_theme`, and set `font_family` or `font_family_fallback` for global family intent; `Md3Typography` bundles black/white family themes with English-like, dense, and tall geometry themes selected through `Md3ScriptCategory`.

Resolution precedence runs token style, then the theme slot, then ancestor `ThemeTypographyPatch` layers from root to nearest, then a `ThemeTypographyStyle` complete custom style. An opt-in `Md3DefaultTextStyle` ancestor makes `BodyMedium` the ambient base for unbound text. Global text scale comes from the nearest foundation `MediaQueryData` text scaler, falling back to `Md3Theme::effective_text_scale`; `ThemeTextScaleClamp::new(min, max)` narrows scaling for a subtree and `ThemeTextScaleClamp::no_scaling()` disables it, while a foundation `TextScaler` ancestor composes inside the clamp.

The demo lets you cycle a sparse `BodyLarge` slot patch's weight, size, tracking, line height, and italic flag, cycle font family and fallback intent, cycle the global text scale through presets, and cycle the subtree clamp mode between off, `0.5–1.0×`, and no scaling. A summary readout reports the resolved `BodyLarge` style, active family, global scale, and clamp mode, while three preview cells compare unclamped global scaling, an ancestor `ThemeTypographyPatch` adding `+2sp` tracking, and the clamped subtree. The global factor is deliberately unbounded for accessibility, so fixed-format surfaces should opt out per subtree. Bevy cannot carry text shadows, baselines, leading distribution, word spacing, or decorations, and dense/tall geometry themes are documented no-ops beyond the category routing.

## Interactive demo

<iframe src="../../demo/material/?sample=material-custom-typography-text-scale" title="Custom Typography & Text Scale interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-custom-typography-text-scale)

## Try it

Cycle the weight, size, tracking, line height, italic, and family/fallback controls and watch the `BodyLarge` patch readout and preview cells update. Cycle the global text scale through its presets, then cycle the subtree clamp mode between off, clamped `0.5–1.0×`, and no scaling to compare how the fixed-format cell behaves.

## Minimal example

```rust
use bevy_ui_material::{
    Md3TextTheme, PartialTypeStyle, ThemeTextScaleClamp, ThemeTypographyPatch,
    TypeScaleToken,
};

let body_patch = PartialTypeStyle::new()
    .with_size_sp(16.0)
    .with_weight(600)
    .with_italic(true);
let text_theme = Md3TextTheme::new()
    .with_slot(TypeScaleToken::BodyLarge, body_patch.clone());
let _ancestor_patch = ThemeTypographyPatch::new(body_patch);
let _fixed_hud = ThemeTextScaleClamp::no_scaling();
let _ = text_theme;
```
