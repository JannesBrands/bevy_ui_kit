# Focus Halo

`CupertinoFocusHalo` is a marker component. It paints Flutter's keyboard-only focus ring on a widget. Add it to widgets that need a visible keyboard focus indicator.

## Usage

Add `CupertinoFocusHalo` to the widget entity. `CupertinoFocusPlugin` runs `sync_cupertino_focus_halo_system` and checks `CupertinoFocusHaloPolicy`.

By default the ring is `CUPERTINO_FOCUS_HALO_WIDTH_DP` (3.5 dp) wide at offset `0.0`. Its colour comes from `cupertino_focus_halo_color` applied to the fixed `ACTIVE_BLUE` basis. Flutter uses this basis, not `primary_color`.

## Options

| Method | Effect |
| --- | --- |
| `CupertinoFocusHaloColor` | Use a different basis colour through the same HSL derivation |
| `CupertinoFocusHaloExactColor` | Paint `focusColor` as-is. Wins over `CupertinoFocusHaloColor` and the default |
| `CupertinoFocusHaloGeometry::new(width_dp, offset_dp)` | Set the ring width and band offset for this carrier |
| `CupertinoFocusHaloPolicy` | Resource that decides when a halo paints, through `paints_halo(focused, focus_visible)` |

## Behaviour

- A pointer press sets `pointer_focus`. It hides the ring and clears `InputFocusVisible`. Keyboard traversal clears the flag and restores `InputFocusVisible`.
- `CupertinoFocusHaloPolicy::paints_halo(focused, focus_visible)` needs three things: the entity is focused, focus came from the keyboard, and focus is visible.
- Flutter's `hasFocus` rules apply. The halo lights when the entity or a descendant holds focus. For visual-part carriers such as a switch track, it also lights when an ancestor holds focus.
- Hosts can set `suppressed` on `CupertinoFocusHaloPolicy`. While it is set, no halo paints, even after keyboard traversal.
- The paint is a layout-neutral `bevy_ui` `Outline`. It never shifts layout and never overwrites the widget border.

## Limitations

- The rounded-superellipse halo shape has no `bevy_ui` equivalent. It is not supported.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-focus-halo" title="Focus Halo interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-focus-halo)

## Try it

- Press Tab to move keyboard focus across the four buttons. Watch the halo on the default ring, the exact red focus color, the 5 dp / 2 dp-offset custom geometry, and the purple halo basis.
- Click a button to hide the halo for pointer focus.
- Toggle **Keyboard focus highlights**. It switches `CupertinoFocusHaloPolicy` between keyboard-only highlighting and pointer-focus highlighting (`pointer_focus`).
- Read the status lines. They report focus and activation events.

## Minimal example

```rust
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::prelude::*;
use bevy::ui_widgets::Button;
use bevy_ui_cupertino::CupertinoFocusHalo;

fn spawn_focusable(commands: &mut Commands) {
    commands.spawn((
        Button,
        TabIndex(0),
        CupertinoFocusHalo,
        Node {
            width: Val::Px(140.0),
            height: Val::Px(44.0),
            ..default()
        },
        BackgroundColor(Color::srgb(0.2, 0.5, 0.9)),
    ));
}
```
