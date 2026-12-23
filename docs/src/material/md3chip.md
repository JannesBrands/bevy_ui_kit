# Md3Chip

`Md3Chip` is the compact Material 3 pill for actions, filters, choices, and user input. Use a toggling kind when activation should change selection. Use `Assist` or `Plain` when activation should act as a button press.

## Usage

Construct a chip with `Md3Chip::new(label, kind)`. Pass one of `Md3ChipKind::Assist`, `Md3ChipKind::Filter`, `Md3ChipKind::Choice`, `Md3ChipKind::Input`, or `Md3ChipKind::Plain`.

`Md3ChipKind::Suggestion` is a deprecated alias. It uses the filter-like token row. Spawn the chip with `.spawn(commands, parent, theme)`.

## Options

| Method | Effect |
| --- | --- |
| `.selected(bool)` | Sets the selected state. |
| `.elevated()` | Uses a tonal container with shadow. |
| `.disabled()` | Disables the chip and applies the disabled tint. |
| `.checkmark()` | Shows a checkmark in the leading slot. |
| `.show_checkmark(false)` | Keeps an avatar visible when a toggling chip is selected. |
| `.avatar()` | Shows an avatar in the leading slot. |
| `.leading_icon("add")` | Shows a Material Symbols icon in the leading slot. |
| `.avatar_entity(entity)` | Shows a pre-spawned entity in the leading slot. |
| `.trailing_remove()` | Adds a separate delete affordance. |
| `.select_duration_secs(...)` | Tunes the selection animation duration. |
| `.enable_duration_secs(...)` | Tunes the enable animation duration. |
| `.tooltip(...)` | Sets the chip tooltip. |
| `.delete_tooltip(...)` | Sets the delete affordance tooltip. |
| `.theme_data(Md3ChipThemeData)` | Overrides chip theming. |
| `.background_color(...)` | Overrides the background colour. |
| `.elevation(...)` | Overrides the elevation. |
| `.shape(...)` | Overrides the shape. |
| `.label_style(...)` | Overrides the label style. |

## Behaviour

### Selection

- `Filter`, `Choice`, and `Input` chips toggle selection on activation. They emit `Md3Toggled`.
- `Assist` and `Plain` chips act as non-toggling buttons.

### Leading slot and delete

- The leading slot can hold a checkmark, an avatar, a Material Symbols icon, or a pre-spawned entity.
- `.trailing_remove()` reports `Md3ChipDeleted` on the chip entity.
- The chip does not despawn itself. Remove or mark the chip in response.

### Appearance and motion

- A flat unselected chip uses an outline border.
- A selected toggling chip uses the secondary-container role.
- An elevated chip uses a tonal container with shadow.
- A disabled chip uses the disabled tint.
- The chip paints a `32 dp` surface inside a `48 dp` touch target.
- Selection and enable changes animate. Colour and checkmark transitions snap under `Md3Theme::reduced_motion`.
- The demo shows all chip kinds: `Add` assist, `Docs` filter, `Choice`, `Ada` input with avatar and delete affordance, `Suggested` suggestion, and `Plain`.
- The demo also shows elevated, icon-leading `Person`, selected-filter, and disabled variants.
- The demo gives status feedback for activation, toggling, and deletion.

## Accessibility

- Chips expose selected and disabled accessibility state.
- The delete button has its own focusable target and label.
- Focus chips and the delete button with `Tab`. Activate them from the keyboard.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3chip" title="Md3Chip interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3chip)

## Try it

- Click `Docs` (filter) or `Choice` to toggle selection and update the status pill.
- Click `Add` (assist) to report `Assist chip activated`.
- Click the trailing remove affordance on `Ada` (input) to delete and despawn that chip. It reports `Input chip "Ada" deleted`.
- Compare the `Suggested`, `Plain`, elevated, `Person`, selected-filter, and disabled variants visually.
- Focus chips and the delete button with `Tab`. Activate them from the keyboard.
- Verify the disabled chip ignores input.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::selection::{Md3Chip, Md3ChipKind};
use bevy_ui_material::Md3Theme;

fn spawn_chips(mut commands: Commands, theme: Res<Md3Theme>, parent: Entity) {
    Md3Chip::new("Add", Md3ChipKind::Assist)
        .leading_icon("add")
        .spawn(&mut commands, parent, &theme);
    Md3Chip::new("Filter", Md3ChipKind::Filter)
        .selected(true)
        .checkmark()
        .spawn(&mut commands, parent, &theme);
    Md3Chip::new("Ada", Md3ChipKind::Input)
        .avatar()
        .trailing_remove()
        .spawn(&mut commands, parent, &theme);
}
```
