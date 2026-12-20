# Component Themes: Selection & Communication

Selection and communication widgets use the same component-theme contract. Selection theme data include `Md3CheckboxThemeData`, `Md3RadioThemeData`, `Md3SwitchThemeData`, `Md3SliderThemeData`, and `Md3ChipThemeData`, alongside menu, dropdown, and picker themes such as `Md3MenuThemeData`, `Md3MenuBarThemeData`, `Md3DropdownMenuThemeData`, `Md3DatePickerThemeData`, and `Md3TimePickerThemeData`. Communication theme data include `Md3BadgeThemeData`, `Md3BannerThemeData`, `Md3ProgressIndicatorThemeData`, `Md3SnackBarThemeData`, `Md3TooltipThemeData`, `Md3SearchBarThemeData`, `Md3SearchViewThemeData`, and `Md3IconThemeData`. Fields cover fills, tracks, thumbs, borders, checkmarks, overlay tints, dimensions, shapes, text styles, badges, and icon axes such as fill, weight, grade, optical size, and opacity.

Per-state colour slots are `Md3StateProperty<SemanticToken>` values resolved with the priority `disabled > error > selected > pressed > dragged > hovered > focused > default`. Resolution is `widget property > builder theme_data clone > Md3Theme field > M3 defaults`, with per-slot fallthrough so a widget can override one state and inherit the rest. Token-backed slots follow the active scheme and repaint at runtime; concrete `Color` fields such as overlay tints stay literal. Standalone theme-data resources are inert value carriers, except the input-decoration theme read per frame by the text-field visual sync.

The demo groups selectable controls (checked, unchecked, and tri-state checkboxes, an icons switch, a volume slider, and a selected filter chip) with communication widgets (a count badge, determinate linear and indeterminate circular progress indicators, a banner, and an on-demand floating snackbar). `Toggle global selection themes` and `Toggle global communication themes` set or clear those fields on `Md3Theme`, `Toggle builder override` rebuilds previews with per-widget `theme_data`, `Show themed snackbar` spawns a snackbar, and `Advance progress 10%` steps the determinate bar. Flutter fields without a Bevy counterpart, such as mouse cursors, splash radii, and some fixed geometry, are deliberately not modelled.

## Interactive demo

<iframe src="../../demo/material/?sample=material-component-themes-selection-communication" title="Component Themes: Selection & Communication interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-component-themes-selection-communication)

## Try it

Interact with the checkbox, tri-state checkbox, switch, slider, filter chip, banner action, and progress controls while toggling `Toggle global selection themes`, `Toggle global communication themes`, and `Toggle builder override`. Use `Show themed snackbar` and `Advance progress 10%` to exercise communication feedback, and compare the builder overrides with the global theme fields.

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
