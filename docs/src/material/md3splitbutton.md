# Md3SplitButton

`Md3SplitButton` joins a primary action button with an adjacent icon trigger that opens an anchored Material menu. Create one with `Md3SplitButton::new("Save")`; it starts as a `Filled`, `Medium` split button. Choose one of the five common-button emphases with `.variant(Md3ButtonVariant::Filled | Tonal | Outlined | Elevated | Text)` and a height tier with `.size(Md3ButtonSize::…)`. `.minimum_height_dp` overrides the primary half's painted height, and `.icon(Md3IconId)` adds a leading glyph to that half.

Supply menu entries with `.item(Md3MenuItem)` or `.items(…)`, using `Md3MenuItem::new(id, label)`. `.menu_open(bool)` sets the initial menu state and `.disabled(bool)` disables both halves together. Spawning returns the container entity, inserts `Md3SplitButtonState { menu_open }` and the `SplitButton { primary, trigger, menu, … }` component, and builds the anchored `Md3Menu` the trigger toggles.

Activating the primary half emits `Activate` on the primary action entity; activating the trigger toggles the menu and emits `Md3Toggled`. The trigger keeps a rounded icon-button hit box while the primary follows the selected variant and size. The demo covers every emphasis with Edit and Share menu items, Small/Medium/Large sizes, and a disabled example. Use the status pill to confirm which half fired and whether the menu opened or closed.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3splitbutton" title="Md3SplitButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3splitbutton)

## Try it

Click the labelled half of a split button to fire its primary action, then click the chevron trigger to open its menu and inspect the Edit and Share items. Check the sizes and confirm the disabled split button ignores both halves.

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
