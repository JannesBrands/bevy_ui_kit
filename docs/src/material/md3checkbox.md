# Md3Checkbox

`Md3Checkbox` is the Material 3 tri-state selection control for one boolean or mixed value. Use it for a single on/off or partial choice.

## Usage

Construct it with `Md3Checkbox::new()`, `Md3Checkbox::checked()`, or `Md3Checkbox::indeterminate()`. Or set the value with `.with_value(Md3CheckboxValue)`. Finish with `.spawn(commands, parent, theme)`. Spawn returns the checkbox entity. It carries `Md3CheckboxState`.

## Options

| Method | Effect |
|---|---|
| `.tristate(true)` | Cycle `Indeterminate` → `Unchecked` → `Checked` → `Indeterminate`. |
| `.error()` | Use validation (error) styling. |
| `.disabled()` | Suppress activation. |
| `.label(...)` | Set the visible text. |
| `.semantic_label(...)` | Override the accessible name. |
| `.theme_data(Md3CheckboxThemeData)` | Override colours for the whole component. |
| `.fill_color(...)`, `.border_color(...)` | Override per state with `Md3StateProperty<SemanticToken>`. |

## Behaviour

A two-state checkbox toggles between `Unchecked` and `Checked`. Clicking or keyboard activation emits `Md3CheckboxChanged`. The checkbox renders the `18 dp` indicator inside the resolved touch target.

`sync_checkbox_value` derives a parent checkbox state from its children. Use it for tree selections.

Colours resolve through semantic roles: primary fill when checked, error for invalid states, on-surface outlines, and interaction state layers.

Transitions snap when `Md3Theme::reduced_motion` is enabled. The checkbox owns no group state. Observe `Md3CheckboxChanged` to keep your own model in sync.

### In the demo

- State matrix: checked, unchecked, indeterminate, error, and disabled variants.
- Interactive `Remember me` and tri-state `Select all` checkboxes. Their state changes appear in the status pill.

## Accessibility

The control exposes the checkbox accessibility role with checked and mixed state. It shows a focus ring. While disabled, it has no tab stop.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3checkbox" title="Md3Checkbox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3checkbox)

## Try it

- Click any checkbox or its label in the matrix or interactive section to toggle it. Or press `Tab` to focus it and use `Space`.
- Interactive boxes update the status pill: `Remember me: <state>` or `Select all: <state>`.
- Keep activating `Select all` to cycle indeterminate, unchecked, and checked.
- Compare the error, disabled, and labelled variants. Confirm disabled checkboxes ignore clicks.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::Md3Checkbox;
use bevy_ui_material::Md3Theme;

fn spawn_checkboxes(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3Checkbox::checked()
        .label("Remember me")
        .spawn(&mut commands, parent, &theme);
    Md3Checkbox::new()
        .tristate(true)
        .label("Select all")
        .spawn(&mut commands, parent, &theme);
    Md3Checkbox::indeterminate()
        .error()
        .label("Partially selected")
        .spawn(&mut commands, parent, &theme);
}
```
