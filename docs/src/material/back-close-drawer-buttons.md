# Back/Close/Drawer Buttons

Back, close, drawer, and end-drawer buttons are thin Material Design 3 wrappers around `Md3IconButton`. Use them for the standard leading actions in an app bar or scaffold.

## Usage

Each builder starts at `Md3ButtonSize::Baseline`. That is a `40 dp` painted surface inside a `48 dp` target. Spawn with `.spawn(commands, parent, theme)`. This is the commands-plus-parent contract.

Free helpers wrap the same builders. Use `md_back_button`, `md_close_button`, `md_drawer_button`, or `md_end_drawer_button`.

## Options

| Method | Effect |
| --- | --- |
| `Md3BackButton::new()` | Uses the `arrow_back` glyph |
| `Md3CloseButton::new()` | Uses the `close` glyph |
| `Md3DrawerButton::new()` | Uses the `menu` glyph |
| `Md3EndDrawerButton::new()` | Uses the `menu` glyph |
| `.icon(Md3IconId)` | Sets the icon |
| `.label(...)` | Sets the label |
| `.disabled(true)` | Disables the button |

## Behaviour

The buttons are ordinary focusable icon buttons. They support ripple, state layer, and focus ring.

They only provide the visual and activation contract. There is no navigator or scaffold binding. The host observes the stock `Activate` event. It can then pop a route, close a dialog, or toggle a drawer.

App bars can imply the drawer, back, or close variant automatically. This happens from an `Md3AppBarLeadingContext` on an ancestor.

## Accessibility

When no explicit label is set, spawn resolves the localized accessible name from `Md3Theme::locale`. It uses `back_button_tooltip`, `close_button_tooltip`, or `drawer_button_tooltip`. In RTL themes, the back button flips `ArrowBack` to `ArrowForward`.

## Limitations

- `Md3EndDrawerButton` uses the same menu glyph and localized drawer tooltip as `Md3DrawerButton`. Distinguish its action through host wiring.
- Default labels are localized at spawn. They do not update if the theme locale changes later.
- Disabled buttons stop focus and activation.

## Interactive demo

<iframe src="../../demo/material/?sample=material-back-close-drawer-buttons" title="Back/Close/Drawer Buttons interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-back-close-drawer-buttons)

## Try it

1. Activate the standard Back, Close, Drawer, and End drawer buttons. Hover to see their localized tooltips.
2. Activate the custom Previous step, Finish, Open navigation, and Open filters buttons.
3. Confirm the status pill reports their activation labels.
4. Verify the disabled row ignores activation.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::{Md3BackButton, Md3CloseButton};
use bevy_ui_material::Md3Theme;

fn spawn_buttons(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3BackButton::new().spawn(commands, parent, theme);
    Md3CloseButton::new().spawn(commands, parent, theme);
}
```
