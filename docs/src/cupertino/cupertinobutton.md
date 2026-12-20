# CupertinoButton

`CupertinoButton` provides Apple's three button emphases through constructors: `CupertinoButton::new(label)` for plain text buttons, `CupertinoButton::tinted(label)` for a translucent primary fill, and `CupertinoButton::filled(label)` for a solid primary surface. Every variant defaults to `CupertinoButtonSize::Large` (20×16 dp padding, 12 dp radius, 44 dp minimum); `size(CupertinoButtonSize::Small | Medium | Large)` switches to the capsule styles with derived padding, radius, minimum, and for `Small` the `action_small` text style. Builders cover `icon(CupertinoIcon)`, arbitrary `content(CupertinoWidgetContent)`, `minimum_size`, `min_size`, `padding`, `border_radius`, `alignment`, `press_slop`, `on_long_press`, `pressed_opacity`, `disabled`, `disabled_color`, `background`, `foreground`, `focus_color`, `autofocus`, and `mouse_cursor`.

Pressing fades the whole surface to 0.4 opacity over 120 ms and releases over 180 ms, with targets queued through `CupertinoButtonPendingFade` while a fade runs. Pointer, keyboard (Enter/Space), and semantic activation all emit `CupertinoActivated`; holding with `on_long_press(true)` emits `CupertinoButtonLongPress` once and suppresses the click for that hold. `CupertinoButtonFocusChanged` reports focus transitions, and enabled buttons carry the keyboard-only focus halo. Disabled buttons reject input and leave the tab order. The demo shows plain/tinted/filled variants, size and icon specimens, disabled and custom-fade buttons, and a long-press button, with live activation, long-press, and focus readouts.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinobutton" title="CupertinoButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinobutton)

## Try it

Click the plain, tinted, and filled buttons and the Small, Medium, Large, and icon specimens; the activation counter logs each `CupertinoActivated` event. Hold **Hold for long press** to see `CupertinoButtonLongPress` instead of a tap, try the three disabled buttons, press Tab to inspect the keyboard-only focus halo, and try **Custom fade 0.25** for its custom pressed opacity.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::prelude::*;
use bevy_ui_cupertino::components::actions::{
    CupertinoActivated, CupertinoButton, CupertinoButtonSize,
};
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_button(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let button = CupertinoButton::filled("Save")
        .size(CupertinoButtonSize::Medium)
        .icon(CupertinoIcon::Checkmark)
        .on_long_press(true)
        .spawn(commands, parent, theme);
    commands
        .entity(button)
        .observe(|_: On<CupertinoActivated>| info!("Save activated"));
}
```
