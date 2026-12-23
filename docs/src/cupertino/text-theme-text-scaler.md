# Text Theme & Text Scaler

`CupertinoTextThemeData` carries Apple's nine named text styles. `CupertinoTextScaler` scales them. Customise the theme when the default styles or scale do not fit your app.

## Usage

The nine styles are `nav_title`, `nav_large_title`, `action`, `action_small`, `nav_action`, `tab_label`, `date_time_picker`, `picker`, and `text`. Customise them with builders such as `with_text`, `with_nav_title`, and `with_tab_label`.

Build a style with `CupertinoTextStyle::new(font_size, font_weight, letter_spacing)`. Refine it with `with_color`, `with_font_family`, `with_font_family_name`, `with_line_height`, `with_decoration`, `with_decoration_color`, `with_shadow`, `with_font_style`, `with_font_features`, and `with_font_variations`.

Use `scaled_font_size` and `scaled_style_size` when you author theme-aware labels.

## Options

| Method | Effect |
| --- | --- |
| `Linear(factor)` | Resolve to `factor` |
| `Clamped { min, max }` | Resolve the base scale clamped to `min` and `max` |
| `NoScaling` | Resolve to `1.0` |
| `Custom(scale)` | Map each font size through `scale` |
| `resolve` / `scale` | Compute scale factors for a base scale |
| `CupertinoThemeData::with_text_scaler` | Apply a scaler to the theme |
| `From<CupertinoTextScaler> for bevy_ui_foundation::TextScaler` | Convert the scaler for subtree scaling |

## Behaviour

- The default styles name `CupertinoSystemText` or `CupertinoSystemDisplay`. They leave the font handle unset. They are projected onto Bevy text at spawn.
- Projection reaches Bevy text: font, size, weight, tracking, line height, decoration strokes, background, foreground, features, and variations.
- Sanitising maps negative or non-finite factors to `1.0`. It allows `0.0`. There is no global clamp.

## Limitations

- Word spacing, decoration style and thickness, and text shadows are carried but not painted. Bevy has no equivalent components for them.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-text-theme-text-scaler" title="Text Theme & Text Scaler interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-text-theme-text-scaler)

## Try it

- Drag the **Base scale** slider between 0.8x and 1.6x.
- Choose **Linear**, **Clamped** (0.9–1.2, shown in the readout), or **No scaling** in the segmented control.
- Watch the nine style samples and the resolved-factor readout update with the live scale.
- Note the decorations card: the underline, strikethrough, and shadow-metadata specimens stay static. They do not scale with the slider.

## Minimal example

```rust
use bevy_ui_cupertino::foundations::colors::CupertinoColors;
use bevy_ui_cupertino::foundations::theme::{
    CupertinoTextDecoration, CupertinoTextScaler, CupertinoTextStyle, CupertinoTextThemeData,
    CupertinoThemeData,
};

fn custom_theme() -> CupertinoThemeData {
    let body = CupertinoTextStyle::new(17.0, 400, -0.41)
        .with_color(CupertinoColors::LABEL)
        .with_decoration(CupertinoTextDecoration::Underline);
    CupertinoThemeData::default()
        .with_text_theme(CupertinoTextThemeData::default().with_text(body))
        .with_text_scaler(CupertinoTextScaler::Clamped { min: 0.8, max: 1.5 })
}
```
