# Interface Level

`CupertinoUserInterfaceLevel` has two values, `Base` and `Elevated`, matching Flutter's distinction between window content and content visually above it. The global level lives in the `CupertinoInterfaceLevel` resource and in `CupertinoThemeData::interface_level`; the theme plugin keeps the two bidirectionally synchronised, so changing either entry point wins on the next frame. Elevated resolution selects the elevated quadrants of `CupertinoDynamicColor` values, which is why surfaces and labels can shift when a view moves into a modal, sheet, popup, or menu context.

For a subtree, attach `CupertinoInterfaceLevelScope::new(level)` or `CupertinoInterfaceLevelScope::elevated()` to an ancestor or to the bound entity itself. The runtime colour sync walks the `ChildOf` chain within `MAX_ANCESTOR_WALK` steps to the nearest scope and falls back to the theme field beyond that depth. Dialogs, sheets, action sheets, popups, and context-menu surfaces stamp an elevated scope on their roots by default. Scopes steer runtime colour bindings only — spawn-time values a builder already authored from a theme remain untouched — and compose independently with `CupertinoThemeScope`, where a nearer level scope still wins the elevation axis while the theme scope supplies brightness and contrast.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-interface-level" title="Interface Level interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-interface-level)

## Try it

Use the Base/Elevated segmented control to change the global interface level and watch the Global level surface, accent chip, and status readout re-resolve; **Toggle Brightness** flips global light/dark as well. The two scoped panels keep their own Base and Elevated levels, demonstrating that the nearer `CupertinoInterfaceLevelScope` wins over the global control.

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
