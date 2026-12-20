# Md3Chip

`Md3Chip` is the compact Material 3 pill for actions, filters, choices, and user input. Construct one with `Md3Chip::new(label, kind)` using `Md3ChipKind::Assist`, `Filter`, `Choice`, `Input`, or `Plain` (the `Suggestion` variant is a deprecated alias for the filter-like token row). Chain `.selected(bool)`, `.elevated()`, `.disabled()`, `.checkmark()`, `.avatar()`, `.leading_icon("add")`, `.avatar_entity(entity)`, `.trailing_remove()`, and `.spawn(commands, parent, theme)`. Filter, choice, and input chips toggle their selection on activation and emit `Md3Toggled`, while assist and plain chips act as non-toggling buttons.

The leading slot can hold a checkmark, an avatar, a Material Symbols icon, or a pre-spawned entity; `.show_checkmark(false)` keeps an avatar visible when a toggling chip is selected. `.trailing_remove()` adds a separate delete affordance that reports `Md3ChipDeleted` on the chip entity — the component does not despawn itself, so hosts remove or mark the chip in response. Chips paint a 32 dp surface inside a 48 dp touch target and animate selection and enable changes; `.select_duration_secs(...)`, `.enable_duration_secs(...)`, `.tooltip(...)`, and `.delete_tooltip(...)` tune those details.

Flat unselected chips use an outline border, selected toggling chips use the secondary-container role, elevated chips use a tonal container with shadow, and disabled chips use the disabled tint; override with `.theme_data(Md3ChipThemeData)`, `.background_color(...)`, `.elevation(...)`, `.shape(...)`, or `.label_style(...)`. Chips expose selected and disabled accessibility state, the delete button has its own focusable target and label, and colour/checkmark transitions snap under `Md3Theme::reduced_motion`. The demo shows all chip kinds (Add assist, Docs filter, Choice, Ada input with avatar and delete affordance, Suggested suggestion, Plain), with status feedback for activation, toggling, and deletion, plus elevated, icon-leading Person, selected-filter, and disabled variants.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3chip" title="Md3Chip interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3chip)

## Try it

Click Docs (filter) or Choice to toggle selection and update the status pill, and click Add (assist) to report `Assist chip activated`. Click the trailing remove affordance on Ada (input) to delete and despawn that chip and report `Input chip "Ada" deleted`. Compare Suggested, Plain, elevated, Person, selected-filter, and disabled variants visually. Focus chips and the delete button with Tab and activate them from the keyboard, and verify the disabled chip ignores input.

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
