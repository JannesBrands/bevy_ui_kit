# Typography Scale

The Material Design 3 type scale is exposed as 30 `TypeScaleToken` values: 15 baseline styles and 15 emphasized counterparts. They cover `Display`, `Headline`, `Title`, `Body`, and `Label` sizes from large to small. Emphasized tokens keep the same size and line height as their baseline twin but raise the font weight, so swapping one for the other does not reflow layout. Each token resolves to a `TypeStyle` through `token.style()`, exposing `font_role`, `size_sp`, `line_height_sp`, `tracking_sp`, and `weight`; `TypeStyle` also provides sanitised `with_*` builders and `lerp`.

Typography is applied at runtime by binding an entity to `ThemeTypography::new(token)`. The `sync_theme_typography_system` registered by `Md3CorePlugin` writes the resolved size, weight, line height, tracking, and font handle into Bevy's `TextFont`, `LineHeight`, and `LetterSpacing` components on the text node and its descendants. Font size scales with the active text scale, tracking stays unscaled, and line height is stored relative to the font so it follows the scaled size. A nearer `ThemeTypographyStyle` custom style outranks a token binding, a `ThemeTextScaleClamp` narrows scaling for a subtree, and icon nodes marked with `Md3ButtonIcon` are skipped so their glyph font weight is preserved.

The demo renders live samples of five baseline/emphasized pairs (`DisplaySmall`, `HeadlineSmall`, `TitleLarge`, `BodyLarge`, and `LabelLarge`), lists metrics for all 30 `TypeScaleToken` values, and lets you pick four preset text scales (`0.75×`, `1.00×`, `1.50×`, `2.00×`) and toggle light/dark appearance. A summary readout reports the active appearance and text scale, and bound sample text and metric labels update live. Colour stays on `ThemeTextColor` bindings rather than in `TypeStyle`, so contrast follows the active colour scheme. Bevy shapes each text run with one font source and has no decoration or shadow slots; use `Md3FontRegistry` to supply real font files.

## Interactive demo

<iframe src="../../demo/material/?sample=material-typography-scale" title="Typography Scale interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-typography-scale)

## Try it

Compare each baseline token with its emphasized twin in the live samples and the all-token metrics table, then choose scale presets `0.75×`, `1.00×`, `1.50×`, or `2.00×` to watch sizes and line heights grow proportionally. Toggle light and dark appearance to confirm bound text colour stays tied to semantic roles.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::{
    SemanticToken, ThemeTextColor, ThemeTypography, TypeScaleToken,
};

fn spawn_heading(mut commands: Commands) {
    commands.spawn((
        Text::new("Weekly report"),
        TextFont::default(),
        ThemeTypography::new(TypeScaleToken::HeadlineSmall),
        ThemeTextColor::new(SemanticToken::OnSurface),
    ));
}
```
