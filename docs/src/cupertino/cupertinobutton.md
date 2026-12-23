# CupertinoButton

`CupertinoButton` provides Apple's three button emphases. Use `new` for a plain text button, `tinted` for a translucent primary fill, and `filled` for a solid primary surface.

## Usage

Create a button with `CupertinoButton::new(label)`, `CupertinoButton::tinted(label)`, or `CupertinoButton::filled(label)`. Chain builder options, then call `.spawn(commands, parent, theme)`.

## Options

| Method | Effect |
| --- | --- |
| `CupertinoButton::new(label)` | Plain text button |
| `CupertinoButton::tinted(label)` | Translucent primary fill |
| `CupertinoButton::filled(label)` | Solid primary surface |
| `size(CupertinoButtonSize::Small \| Medium \| Large)` | Capsule style; default `Large` has 20×16 dp padding, 12 dp radius, 44 dp minimum |
| `icon(CupertinoIcon)` | Add an icon |
| `content(CupertinoWidgetContent)` | Set arbitrary content |
| `minimum_size` | Set the minimum size |
| `min_size` | Set the minimum size |
| `padding` | Set the padding |
| `border_radius` | Set the border radius |
| `alignment` | Set the alignment |
| `press_slop` | Set the press slop |
| `on_long_press` | Enable long press with `on_long_press(true)` |
| `pressed_opacity` | Set the custom pressed opacity |
| `disabled` | Disable the button |
| `disabled_color` | Set the disabled colour |
| `background` | Set the background |
| `foreground` | Set the foreground |
| `focus_color` | Set the focus colour |
| `autofocus` | Enable autofocus |
| `mouse_cursor` | Set the mouse cursor |

## Behaviour

- Sizes switch between capsule styles with derived padding, radius, and minimum. `Small` also uses the `action_small` text style.
- Pressing fades the whole surface to 0.4 opacity over 120 ms and releases over 180 ms. Targets queue through `CupertinoButtonPendingFade` while a fade runs.
- Pointer, keyboard (Enter/Space), and semantic activation all emit `CupertinoActivated`.
- Holding with `on_long_press(true)` emits `CupertinoButtonLongPress` once. It suppresses the click for that hold.
- Disabled buttons reject input and leave the tab order.

- The demo reports live activation, long-press, and focus readouts.

## Accessibility

- `CupertinoButtonFocusChanged` reports focus transitions.
- Enabled buttons carry the keyboard-only focus halo.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinobutton" title="CupertinoButton interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinobutton)

## Try it

- Click the plain, tinted, and filled buttons and the Small, Medium, Large, and icon specimens. The activation counter logs each `CupertinoActivated` event.
- Hold **Hold for long press**. You get `CupertinoButtonLongPress` instead of a tap.
- Try the three disabled buttons.
- Press Tab to inspect the keyboard-only focus halo.
- Try **Custom fade 0.25** for its custom pressed opacity.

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
