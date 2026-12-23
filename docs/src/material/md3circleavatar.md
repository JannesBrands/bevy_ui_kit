# Md3CircleAvatar

`Md3CircleAvatar` is the circular identity surface for a person or entity. Create it with `Md3CircleAvatar::new()`, which defaults to a 40 dp diameter in the Material 3 `PrimaryContainer`/`OnPrimaryContainer` roles, then set content with `.with_initials("AB")`. Size it with `.with_radius(radius_dp)`, which sets both minimum and maximum radius, or independently with `.with_min_radius` and `.with_max_radius`; the last conflicting call wins, matching Flutter's mutual-exclusion rule. `.with_label("Ada Byron")` overrides the accessible name, which otherwise defaults to the initials or `"Avatar"`.

Colours can be overridden per instance with `.with_background_color` and `.with_foreground_color`; an explicit colour detaches that node from the theme binding so theme sync will not overwrite it. `spawn(commands, parent, theme)` inserts `Md3CircleAvatarState` and `Md3CircleAvatarTransition` and exposes the entity as an image role with the resolved label. The initials paint in `titleMedium` without text scaling, matching Flutter's no-scaling avatar treatment. Changing the state diameter (minimum or maximum) or background colour starts a 200 ms linear transition. Setting or removing the maximum applies directly. Reduced Motion snaps in the same frame.

The builder models initials and the default container roles only; arbitrary images, icons, or custom container tokens require composing your own nodes with the same geometry. The demo shows small, default, medium, large, and custom-colour avatars, plus an interactive profile that switches name, initials, and diameter.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3circleavatar" title="Md3CircleAvatar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3circleavatar)

## Try it

Compare the 32, 40, 48, and 56 dp specimens and the custom tertiary-container colours. Press Switch profile to cycle the interactive avatar's initials and diameter and watch the 200 ms resize transition; Message and Call report activation events.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::Md3CircleAvatar;

fn spawn_avatar(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3CircleAvatar::new()
        .with_radius(20.0)
        .with_initials("AB")
        .with_label("Ada Byron")
        .spawn(commands, parent, theme);
}
```
