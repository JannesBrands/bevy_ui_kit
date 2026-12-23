# Md3CircleAvatar

`Md3CircleAvatar` is the circular identity surface for a person or entity. Use it for a simple avatar that shows initials.

## Usage

Create it with `Md3CircleAvatar::new()`. It defaults to a `40 dp` diameter in the Material 3 `PrimaryContainer` and `OnPrimaryContainer` roles.

Set the content with `.with_initials("AB")`. Spawn it with `spawn(commands, parent, theme)`.

`spawn(commands, parent, theme)` inserts `Md3CircleAvatarState` and `Md3CircleAvatarTransition`. It also exposes the entity as an image role.

## Options

| Method | Effect |
| --- | --- |
| `.with_initials("AB")` | Sets the initials content. |
| `.with_radius(radius_dp)` | Sets both minimum and maximum radius. |
| `.with_min_radius` | Sets the minimum radius independently. |
| `.with_max_radius` | Sets the maximum radius independently. |
| `.with_label("Ada Byron")` | Overrides the accessible name. |
| `.with_background_color` | Overrides the background colour for this instance. |
| `.with_foreground_color` | Overrides the foreground colour for this instance. |

Size has one conflict rule. The last conflicting call wins. This matches the mutual-exclusion rule in Flutter.

## Behaviour

- An explicit colour detaches that node from the theme binding. Theme sync will not overwrite it.
- The initials paint in `titleMedium` without text scaling. This matches the no-scaling avatar treatment in Flutter.
- Changing the state diameter (minimum or maximum) or background colour starts a `200 ms` linear transition.
- Setting or removing the maximum applies directly.
- `Reduced Motion` snaps in the same frame.
- The demo shows small, default, medium, large, and custom-colour avatars. It also shows an interactive profile that switches name, initials, and diameter.

## Accessibility

- The entity is exposed as an image role with the resolved label.
- The accessible name defaults to the initials or `"Avatar"`. Use `.with_label("Ada Byron")` to override it.

## Limitations

- The builder models initials and the default container roles only.
- Arbitrary images, icons, or custom container tokens require composing your own nodes with the same geometry.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3circleavatar" title="Md3CircleAvatar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3circleavatar)

## Try it

- Compare the specimens at `32 dp`, `40 dp`, `48 dp`, and `56 dp`. Compare the custom `tertiary-container` colours.
- Press `Switch profile` to cycle the interactive avatar's initials and diameter. Watch the `200 ms` resize transition.
- `Message` and `Call` report activation events.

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
