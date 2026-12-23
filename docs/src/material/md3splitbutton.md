# Md3SplitButton

`Md3SplitButton` joins a primary action button to an icon trigger next to it. The trigger opens an anchored Material menu. Use it when one main action also needs related alternatives.

## Usage

Create one with `Md3SplitButton::new("Save")`. It starts as a `Filled`, `Medium` split button.

Supply menu entries with `.item(Md3MenuItem)` or `.items(…)`. Build each entry with `Md3MenuItem::new(id, label)`.

Spawning returns the container entity. It inserts `Md3SplitButtonState` with `menu_open`. It also inserts the `SplitButton` component with `primary`, `trigger`, and `menu`. It builds the anchored `Md3Menu` that the trigger toggles.

## Options

| Method | Effect |
| --- | --- |
| `.variant(Md3ButtonVariant::Filled \| Tonal \| Outlined \| Elevated \| Text)` | Pick one of the five common-button emphases. |
| `.size(Md3ButtonSize::…)` | Pick a height tier. |
| `.minimum_height_dp` | Override the primary half's painted height. |
| `.icon(Md3IconId)` | Add a leading glyph to the primary half. |
| `.item(Md3MenuItem)` | Add one menu entry. |
| `.items(…)` | Add several menu entries. |
| `.menu_open(bool)` | Set the initial menu state. |
| `.disabled(bool)` | Disable both halves together. |

## Behaviour

Activating the primary half emits `Activate` on the primary action entity. Activating the trigger toggles the menu. It emits `Md3Toggled`.

The trigger keeps a rounded icon-button hit box. The primary half follows the selected variant and size.

The demo covers every emphasis with **Edit** and **Share** menu items. It shows `Small`, `Medium`, and `Large` sizes. It also shows a disabled example. Use the status pill to confirm which half fired and whether the menu opened or closed.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3splitbutton" title="Md3SplitButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3splitbutton)

## Try it

1. Click the labelled half to fire its primary action.
2. Click the chevron trigger to open the menu. Inspect the **Edit** and **Share** items.
3. Check the sizes. Confirm that the disabled split button ignores both halves.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::actions::{Md3ButtonVariant, Md3SplitButton};
use bevy_ui_material::components::selection::Md3MenuItem;

fn spawn_split(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3SplitButton::new("Save")
        .variant(Md3ButtonVariant::Filled)
        .item(Md3MenuItem::new("save-copy", "Save as copy"))
        .item(Md3MenuItem::new("save-template", "Save as template"))
        .spawn(commands, parent, theme);
}
```
