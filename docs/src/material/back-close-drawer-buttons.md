# Back/Close/Drawer Buttons

Back, close, drawer, and end-drawer buttons are thin Material Design 3 wrappers around `Md3IconButton`. Each builder starts at `Md3ButtonSize::Baseline` (a 40 dp painted surface inside a 48 dp target) with a fixed default glyph: `Md3BackButton::new()` uses `arrow_back`, `Md3CloseButton::new()` uses `close`, and `Md3DrawerButton::new()` / `Md3EndDrawerButton::new()` use `menu`. All four support `.icon(Md3IconId)`, `.label(...)`, and `.disabled(true)`, and spawn through the commands-plus-parent contract `.spawn(commands, parent, theme)`. Free helpers `md_back_button`, `md_close_button`, `md_drawer_button`, and `md_end_drawer_button` wrap the same builders.

When no explicit label is set, spawn resolves the localized accessible name from `Md3Theme::locale` through `back_button_tooltip`, `close_button_tooltip`, and `drawer_button_tooltip`; the back button also flips `ArrowBack` to `ArrowForward` in RTL themes. The buttons are ordinary focusable icon buttons with ripple, state layer, and focus ring support. They only provide the visual and activation contract: there is no navigator or scaffold binding, so hosts observe the stock `Activate` event to pop a route, close a dialog, or toggle a drawer. App bars can imply the drawer, back, or close variant automatically from an `Md3AppBarLeadingContext` on an ancestor.

Known limitations: `Md3EndDrawerButton` uses the same menu glyph and localized drawer tooltip as `Md3DrawerButton`, so distinguish its action through host wiring; default labels are localized at spawn and do not update if the theme locale changes later; and disabled buttons stop focus and activation.

## Interactive demo

<iframe src="../../demo/material/?sample=material-back-close-drawer-buttons" title="Back/Close/Drawer Buttons interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-back-close-drawer-buttons)

## Try it

Activate the standard Back, Close, Drawer, and End drawer buttons (hovering shows their localized tooltips) and the custom Previous step, Finish, Open navigation, and Open filters buttons; confirm the status pill reports their activation labels, and verify the disabled row ignores activation.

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
