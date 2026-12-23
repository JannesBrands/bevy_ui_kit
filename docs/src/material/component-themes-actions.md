# Component Themes: Actions

Action widgets share `Md3ButtonStyle`. It is a flat, cloneable set of `Option` overrides. Use the matching theme data type to style each button family.

## Usage

`Md3ButtonStyle` covers per-state foreground, background, shadow, surface-tint, padding, text-style, and icon-size properties. It covers them through `Md3StateProperty<T>`. It also covers resting and per-state elevation, overlay tints, outline width/colour, corner radius, visual density, animation duration, and feedback.

Component theme data wrap styles for each button family. Use `Md3FilledButtonThemeData`. It is also used by filled-tonal. Use `Md3ElevatedButtonThemeData`, `Md3OutlinedButtonThemeData`, `Md3TextButtonThemeData`, `Md3IconButtonThemeData`, or `Md3SegmentedButtonThemeData`. `Md3ToggleButtonsThemeData` and `Md3FloatingActionButtonThemeData` carry fields.

The legacy M2 bridge `Md3ButtonThemeData` sits below the variant themes for common buttons.

## Options

Builder-level clones include:

| Method | Effect |
| --- | --- |
| `filled_theme_data` | Builder-level style clone |
| `elevated_theme_data` | Builder-level style clone |
| `outlined_theme_data` | Builder-level style clone |
| `text_theme_data` | Builder-level style clone |
| `theme_data` | Builder-level style clone |

## Behaviour

Resolution proceeds per field, in this order:

1. The widget's own spec or `style`.
2. A builder-level clone, such as those above.
3. The matching field on `Md3Theme`.
4. M3 defaults.

The matching `Md3Theme` fields are `filled_button_theme`, `elevated_button_theme`, `outlined_button_theme`, `text_button_theme`, `icon_button_theme`, `floating_action_button_theme`, `segmented_button_theme`, `toggle_buttons_theme`, and `button_theme`.

State properties fall through slot by slot. A widget override for one state inherits the remaining states from the theme. Styles resolve at spawn. Toggle repaints keep the variant palette with the style's disabled colours.

### Demo

The demo renders common buttons side by side. They are filled, tonal, elevated, outlined, text, and disabled. It also renders filled and toggle icon buttons. It renders standard, extended, and disabled FABs. It renders a single-select segmented button and multi-select toggle buttons.

`Toggle global action themes` sets or clears the action theme fields on `Md3Theme`. `Toggle builder override` rebuilds the previews with per-widget `theme_data`/style overrides. Those overrides win over global fields. Changing segmented or toggle selections updates the status pill.

## Limitations

- Standalone resources are inert value carriers. Spawns do not query the World.
- Mouse cursors, splash factories, alignment, clip behaviour, and builder callbacks are deliberately unmodelled Flutter fields. Observe ECS events such as `Activate` and `Md3Toggled` instead.

## Interactive demo

<iframe src="../../demo/material/?sample=material-component-themes-actions" title="Component Themes: Actions interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-component-themes-actions)

## Try it

1. Compare the common buttons, icon buttons, FABs, segmented button, and toggle buttons.
2. Use `Toggle global action themes` and `Toggle builder override`. See which layer wins.
3. Change the segmented and toggle selections. Confirm they stay interactive.
4. Check that they report indices in the status pill.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::{
    Md3ButtonStyle, Md3CommonButton, Md3FilledButtonThemeData, Md3Theme, SemanticToken,
};

fn spawn_actions(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let fill = theme.color_scheme().color(SemanticToken::Tertiary);
    let filled_theme = Md3FilledButtonThemeData {
        style: Some(Md3ButtonStyle::empty().background_color(fill)),
    };
    let _ = Md3CommonButton::new("Save")
        .filled_theme_data(filled_theme)
        .spawn(commands, parent, theme);
}
```
