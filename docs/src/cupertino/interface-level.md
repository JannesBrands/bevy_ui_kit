# Interface Level

`CupertinoUserInterfaceLevel` has two values, `Base` and `Elevated`. They match Flutter's split between window content and content visually above it. Use the level to give modal surfaces the elevated colour variants.

## Usage

The global level lives in two places: the `CupertinoInterfaceLevel` resource and `CupertinoThemeData::interface_level`. The theme plugin keeps the two in sync both ways. Change either one and the change wins on the next frame.

For one subtree, attach `CupertinoInterfaceLevelScope::new(level)` or `CupertinoInterfaceLevelScope::elevated()`. Put it on an ancestor, or on the bound entity itself.

## Behaviour

- Elevated resolution selects the elevated quadrants of `CupertinoDynamicColor` values. Surfaces and labels can therefore shift in a modal, sheet, popup, or menu context.
- The runtime colour sync walks the `ChildOf` chain within `MAX_ANCESTOR_WALK` steps. It uses the nearest scope. Beyond that depth, it falls back to the theme field.
- Dialogs, sheets, action sheets, and popups stamp an elevated scope on their roots by default.
- Scopes steer runtime colour bindings only. Spawn-time values a builder already authored from a theme stay untouched.
- Scopes compose with `CupertinoThemeScope`. A nearer level scope wins the elevation axis. The theme scope supplies brightness and contrast.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-interface-level" title="Interface Level interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-interface-level)

## Try it

- Use the Base/Elevated segmented control to change the global interface level. Watch the Global level surface, accent chip, and status readout re-resolve.
- Press **Toggle Brightness** to flip global light and dark as well.
- Compare the two scoped panels. They keep their own Base and Elevated levels. The nearer `CupertinoInterfaceLevelScope` wins over the global control.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::foundations::colors::{CupertinoColors, CupertinoInterfaceLevelScope};
use bevy_ui_cupertino::foundations::theme::{CupertinoBgColor, CupertinoTextColor};

fn spawn_elevated(commands: &mut Commands) {
    commands
        .spawn((
            CupertinoInterfaceLevelScope::elevated(),
            Node {
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(16.0)),
                ..default()
            },
            CupertinoBgColor(CupertinoColors::SYSTEM_BACKGROUND),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("Elevated surface"),
                CupertinoTextColor(CupertinoColors::LABEL),
            ));
        });
}
```
