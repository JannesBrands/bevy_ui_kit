# Typography Scale

The Material Design 3 type scale is exposed as 30 `TypeScaleToken` values. Use a token when text needs a standard Material size, weight, and spacing.

## Usage

Resolve a token to a `TypeStyle` through `token.style()`.

Apply typography at runtime by binding an entity to `ThemeTypography::new(token)`. The sync then updates the text node and its descendants.

## Options

There are 15 baseline styles and 15 emphasized counterparts. They cover `Display`, `Headline`, `Title`, `Body`, and `Label` sizes, from large to small.

Each token resolves to a `TypeStyle`. It exposes:

- `font_role`
- `size_sp`
- `line_height_sp`
- `tracking_sp`
- `weight`

`TypeStyle` also provides sanitised `with_*` builders and `lerp`.

## Behaviour

### Emphasized tokens

Emphasized tokens keep the same size and line height as their baseline twin. They raise the font weight instead. Swapping one for the other does not reflow layout.

### Runtime sync

The system `sync_theme_typography_system`, registered by `Md3CorePlugin`, writes the resolved values. It writes size, weight, line height, tracking, and font handle. It writes them into `TextFont`, `LineHeight`, and `LetterSpacing`.

- Font size scales with the active text scale.
- Tracking stays unscaled.
- Line height is stored relative to the font. It follows the scaled size.

### Overrides

- A nearer `ThemeTypographyStyle` custom style outranks a token binding.
- A `ThemeTextScaleClamp` narrows scaling for a subtree.
- Icon nodes marked with `Md3ButtonIcon` are skipped. Their glyph font weight is preserved.

## Limitations

- Colour stays on `ThemeTextColor` bindings, not in `TypeStyle`. Contrast follows the active colour scheme.
- Bevy shapes each text run with one font source. It has no decoration or shadow slots.
- Use `Md3FontRegistry` to supply real font files.

## Interactive demo

<iframe src="../../demo/material/?sample=material-typography-scale" title="Typography Scale interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-typography-scale)

## Try it

- Compare each baseline token with its emphasized twin in the live samples.
- The demo shows five pairs: `DisplaySmall`, `HeadlineSmall`, `TitleLarge`, `BodyLarge`, and `LabelLarge`.
- Check the metrics table for all 30 `TypeScaleToken` values.
- Choose scale presets `0.75×`, `1.00×`, `1.50×`, or `2.00×`.
- Watch sizes and line heights grow proportionally. Bound sample text and metric labels update live.
- Read the active appearance and text scale in the summary readout.
- Toggle light and dark appearance. Confirm bound text colour stays tied to semantic roles.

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
