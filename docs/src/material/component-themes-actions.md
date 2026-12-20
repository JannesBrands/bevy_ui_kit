# Component Themes: Actions

Action widgets share `Md3ButtonStyle`, a flat, cloneable set of `Option` overrides. It covers per-state foreground, background, shadow, surface-tint, padding, text-style, and icon-size properties through `Md3StateProperty<T>`, plus resting and per-state elevation, overlay tints, outline width/colour, corner radius, visual density, animation duration, and feedback. Component theme data wrap styles for each button family: `Md3FilledButtonThemeData` (also used by filled-tonal), `Md3ElevatedButtonThemeData`, `Md3OutlinedButtonThemeData`, `Md3TextButtonThemeData`, `Md3IconButtonThemeData`, `Md3SegmentedButtonThemeData`, and the field-carrying `Md3ToggleButtonsThemeData` and `Md3FloatingActionButtonThemeData`. The legacy M2 bridge `Md3ButtonThemeData` sits below the variant themes for common buttons.

Resolution proceeds per field from the widget's own spec or `style`, then a builder-level clone such as `filled_theme_data`, `elevated_theme_data`, `outlined_theme_data`, `text_theme_data`, or `theme_data`, then the matching field on `Md3Theme` (`filled_button_theme`, `elevated_button_theme`, `outlined_button_theme`, `text_button_theme`, `icon_button_theme`, `floating_action_button_theme`, `segmented_button_theme`, `toggle_buttons_theme`, `button_theme`), and finally M3 defaults. State properties fall through slot by slot, so a widget override for one state inherits the remaining states from the theme. Styles resolve at spawn; toggle repaints keep the variant palette with the style's disabled colours, and standalone resources are inert value carriers because spawns do not query the World.

The demo renders common buttons (filled, tonal, elevated, outlined, text, and disabled), filled and toggle icon buttons, standard, extended, and disabled FABs, a single-select segmented button, and multi-select toggle buttons side by side. `Toggle global action themes` sets or clears the action theme fields on `Md3Theme`, and `Toggle builder override` rebuilds the previews with per-widget `theme_data`/style overrides that win over global fields; changing segmented or toggle selections updates the status pill. Deliberately unmodelled Flutter fields include mouse cursors, splash factories, alignment, clip behaviour, and builder callbacks; observe ECS events such as `Activate` and `Md3Toggled` instead.

## Interactive demo

<iframe src="../../demo/material/?sample=material-component-themes-actions" title="Component Themes: Actions interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-component-themes-actions)

## Try it

Compare the common buttons, icon buttons, FABs, segmented button, and toggle buttons while using `Toggle global action themes` and `Toggle builder override` to see which layer wins. Change the segmented and toggle selections to confirm they stay interactive and report indices in the status pill.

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
