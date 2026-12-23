# Custom Typography & Text Scale

`Md3TextTheme` mirrors Flutter's `TextTheme` as fifteen optional slots keyed by the baseline `TypeScaleToken` values. Use sparse patches to adjust one slot at a time.

## Usage

Each slot holds a sparse `PartialTypeStyle` patch. It does not hold a complete style. All fields are optional: `size_sp`, `line_height_sp`, `tracking_sp`, and `weight`. The rest are `font_role`, `font_family`, `font_family_fallback`, and `italic`. Unset fields inherit from the next layer down.

Attach a theme through `Md3Theme::text_theme` or `primary_text_theme`. Set `font_family` or `font_family_fallback` for global family intent.

`Md3Typography` bundles black/white family themes with English-like, dense, and tall geometry themes. They are selected through `Md3ScriptCategory`.

## Options

| Method | Effect |
| --- | --- |
| `PartialTypeStyle::merge_over` | Composes patches field-wise |
| `Md3TextTheme::resolved_style` | Applies a slot over the token defaults |
| `Md3Theme::text_theme` | Attaches a text theme |
| `primary_text_theme` | Attaches a primary text theme |
| `ThemeTextScaleClamp::new(min, max)` | Narrows scaling for a subtree |
| `ThemeTextScaleClamp::no_scaling()` | Disables scaling for a subtree |

`Md3TextThemeApply` provides multiplicative and additive adjustments.

## Behaviour

Resolution precedence runs in this order:

1. Token style.
2. Theme slot.
3. Ancestor `ThemeTypographyPatch` layers, from root to nearest.
4. `ThemeTypographyStyle` complete custom style.

An opt-in `Md3DefaultTextStyle` ancestor makes `BodyMedium` the ambient base for unbound text.

Global text scale comes from the nearest foundation `MediaQueryData` text scaler. It falls back to `Md3Theme::effective_text_scale`. A foundation `TextScaler` ancestor composes inside the clamp.

The global factor is deliberately unbounded for accessibility. Fixed-format surfaces should opt out per subtree.

### Demo

The demo cycles a sparse `BodyLarge` slot patch's weight, size, tracking, line height, and italic flag. It cycles font family and fallback intent. It cycles the global text scale through presets. It cycles the subtree clamp mode between off, `0.5–1.0×`, and no scaling.

A summary readout reports the resolved `BodyLarge` style, active family, global scale, and clamp mode. Three preview cells compare unclamped global scaling, an ancestor `ThemeTypographyPatch` adding `+2sp` tracking, and the clamped subtree.

## Limitations

- Bevy cannot carry text shadows, baselines, leading distribution, word spacing, or decorations.
- Dense/tall geometry themes are documented no-ops beyond the category routing.

## Interactive demo

<iframe src="../../demo/material/?sample=material-custom-typography-text-scale" title="Custom Typography & Text Scale interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-custom-typography-text-scale)

## Try it

1. Cycle the weight, size, tracking, line height, italic, and family/fallback controls. Watch the `BodyLarge` patch readout and preview cells update.
2. Cycle the global text scale through its presets.
3. Cycle the subtree clamp mode between off, clamped `0.5–1.0×`, and no scaling.
4. Compare how the fixed-format cell behaves.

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
