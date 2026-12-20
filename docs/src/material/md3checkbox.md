# Md3Checkbox

`Md3Checkbox` is the Material 3 tri-state selection control for a single boolean or mixed value. Construct it with `Md3Checkbox::new()`, `Md3Checkbox::checked()`, or `Md3Checkbox::indeterminate()`, or set the value explicitly with `.with_value(Md3CheckboxValue)`. Calling `.spawn(commands, parent, theme)` returns the checkbox entity, which carries `Md3CheckboxState` and renders the 20 dp indicator inside the resolved touch target.

A two-state checkbox toggles between `Unchecked` and `Checked`; `.tristate(true)` cycles `Indeterminate -> Unchecked -> Checked -> Indeterminate`. Use `.error()` for validation styling, `.disabled()` to suppress activation, `.label(...)` for visible text, and `.semantic_label(...)` to override the accessible name. Clicking or keyboard activation emits `Md3CheckboxChanged`, and `sync_checkbox_value` can derive a parent checkbox state from its children when you build tree selections. The demo includes a state matrix of checked, unchecked, indeterminate, error, and disabled variants, plus interactive Remember me and tri-state Select all checkboxes whose state changes appear in the status pill.

Colours resolve through semantic roles — primary fill for checked, error for invalid states, on-surface outlines, and interaction state layers — and can be overridden per component with `.theme_data(Md3CheckboxThemeData)` or per state with `.fill_color(...)` and `.border_color(...)` using `Md3StateProperty<SemanticToken>`. The control exposes the checkbox accessibility role with checked/mixed state, a focus ring, and no tab stop while disabled; transitions snap when `Md3Theme::reduced_motion` is enabled. The component owns no group state, so hosts observe `Md3CheckboxChanged` to keep their own models in sync.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3checkbox" title="Md3Checkbox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3checkbox)

## Try it

Click any checkbox or its label in the state matrix or interactive section to toggle it, or press Tab to focus it and use Space. The interactive Remember me and Select all (tri-state) boxes update the status pill with `Remember me: <state>` or `Select all: <state>`; keep activating Select all to cycle indeterminate, unchecked, and checked. Compare the error, disabled, and labelled variants, and confirm the disabled checkboxes ignore clicks.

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
