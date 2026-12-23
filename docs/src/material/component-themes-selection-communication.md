# Component Themes: Selection & Communication

Selection and communication widgets use the same component-theme contract. Match each widget to its theme data type below.

## Usage

Selection theme data include `Md3CheckboxThemeData`, `Md3RadioThemeData`, `Md3SwitchThemeData`, `Md3SliderThemeData`, and `Md3ChipThemeData`. They sit alongside menu, dropdown, and picker themes. Examples are `Md3MenuThemeData`, `Md3MenuBarThemeData`, `Md3DropdownMenuThemeData`, `Md3DatePickerThemeData`, and `Md3TimePickerThemeData`.

Communication theme data include `Md3BadgeThemeData`, `Md3BannerThemeData`, `Md3ProgressIndicatorThemeData`, `Md3SnackBarThemeData`, `Md3TooltipThemeData`, `Md3SearchBarThemeData`, `Md3SearchViewThemeData`, and `Md3IconThemeData`.

Fields cover fills, tracks, thumbs, borders, checkmarks, overlay tints, dimensions, shapes, text styles, and badges. They cover icon axes such as fill, weight, grade, optical size, and opacity.

## Behaviour

Per-state colour slots are `Md3StateProperty<SemanticToken>` values. They resolve with this priority: `disabled > error > selected > pressed > dragged > hovered > focused > default`.

Resolution follows this order:

1. Widget property.
2. Builder `theme_data` clone.
3. `Md3Theme` field.
4. M3 defaults.

Fallthrough is per slot. A widget can override one state and inherit the rest.

Token-backed slots follow the active scheme. They repaint at runtime. Concrete `Color` fields, such as overlay tints, stay literal.

### Demo

The demo groups selectable controls together. They are checked, unchecked, and tri-state checkboxes. They are an icons switch, a volume slider, and a selected filter chip. Communication widgets sit alongside. They are a count badge, determinate linear and indeterminate circular progress indicators, a banner, and an on-demand floating snackbar.

`Toggle global selection themes` and `Toggle global communication themes` set or clear those fields on `Md3Theme`. `Toggle builder override` rebuilds previews with per-widget `theme_data`. `Show themed snackbar` spawns a snackbar. `Advance progress 10%` steps the determinate bar.

## Limitations

- Standalone theme-data resources are inert value carriers. The exception is the input-decoration theme. The text-field visual sync reads it per frame.
- Flutter fields without a Bevy counterpart are deliberately not modelled. Examples are mouse cursors, splash radii, and some fixed geometry.

## Interactive demo

<iframe src="../../demo/material/?sample=material-component-themes-selection-communication" title="Component Themes: Selection & Communication interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-component-themes-selection-communication)

## Try it

1. Interact with the checkbox, tri-state checkbox, switch, slider, filter chip, banner action, and progress controls.
2. Toggle `Toggle global selection themes`, `Toggle global communication themes`, and `Toggle builder override`.
3. Use `Show themed snackbar` and `Advance progress 10%` to exercise communication feedback.
4. Compare the builder overrides with the global theme fields.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::foundations::state_property::Md3StateProperty;
use bevy_ui_material::{
    Md3Chip, Md3ChipKind, Md3ChipThemeData, Md3Theme, SemanticToken, ShapeSpec,
};

fn spawn_filter_chip(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let chip_theme = Md3ChipThemeData {
        background_color: Some(
            Md3StateProperty::constant(SemanticToken::SecondaryContainer),
        ),
        shape: Some(ShapeSpec::symmetrical(8.0)),
        ..Md3ChipThemeData::default()
    };
    let _ = Md3Chip::new("Filter", Md3ChipKind::Filter)
        .selected(true)
        .theme_data(chip_theme)
        .spawn(commands, parent, theme);
}
```
