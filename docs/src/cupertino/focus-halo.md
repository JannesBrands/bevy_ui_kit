# Focus Halo

`CupertinoFocusHalo` is a marker component that paints Flutter's keyboard-only focus ring as a layout-neutral `bevy_ui` `Outline`. `CupertinoFocusPlugin` runs `sync_cupertino_focus_halo_system`, which checks `CupertinoFocusHaloPolicy`: a pointer press sets `pointer_focus`, hides the ring, and clears `InputFocusVisible`; keyboard traversal clears the flag and restores it. `CupertinoFocusHaloPolicy::paints_halo(focused, focus_visible)` requires focused, keyboard-driven focus, and visible focus. Flutter's `hasFocus` semantics apply: a halo lights when its entity or a descendant holds focus, or when an ancestor holds focus for visual-part carriers such as a switch track.

The default ring is `CUPERTINO_FOCUS_HALO_WIDTH_DP` (3.5 dp) at offset `0.0`, coloured by `cupertino_focus_halo_color` from the fixed `ACTIVE_BLUE` basis rather than `primary_color`, matching Flutter. `CupertinoFocusHaloColor` supplies a different dynamic basis through the same HSL derivation, `CupertinoFocusHaloExactColor` paints a verbatim `focusColor` and wins over both, and `CupertinoFocusHaloGeometry::new(width_dp, offset_dp)` tunes ring width and band offset per carrier. Outline paint never shifts layout or overwrites the widget border. The rounded-superellipse halo shape has no `bevy_ui` equivalent and is not supported.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-focus-halo" title="Focus Halo interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-focus-halo)

## Try it

Press Tab to move keyboard focus across the four buttons and watch the keyboard-only halo appear on the default ring, the exact red focus color, the 5 dp/2 dp-offset custom geometry, and the purple halo basis; click a button to suppress the halo for pointer focus. The Keyboard focus highlights switch toggles `CupertinoFocusHaloPolicy` between keyboard-only highlighting and pointer-focus highlighting (`pointer_focus`), and the status lines report focus and activation events.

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
