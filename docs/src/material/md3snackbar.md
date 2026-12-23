# Md3Snackbar

`Md3Snackbar` is a short feedback bar at the bottom of a surface. Use it to confirm an action, such as "Draft saved", or to offer undo.

## Usage

Start with `Md3Snackbar::new("Draft saved")`. By default it uses the `Fixed` behaviour, swipe-down dismissal, and a visible duration of `4` seconds.

Call `spawn(commands, parent, theme)` to create a standalone bar. It removes itself after the `250 ms` exit transition. Use `Md3SnackbarQueue` when several bars must run one after another.

## Options

| Method | Effect |
| --- | --- |
| `.with_behavior(Md3SnackbarBehavior::Fixed \| Md3SnackbarBehavior::Floating)` | Set placement. `Fixed` is the default. |
| `.fixed()` / `.floating()` | Shortcuts for the two behaviours above. |
| `.with_action("Undo")` | Add an inline action button. |
| `.with_close_icon()` / `.show_close_icon(bool)` | Show or hide the trailing close icon. |
| `.with_width(dp)` | Limit the width of a floating bar. |
| `.with_duration(secs)` | Set how long the bar stays visible. |
| `.persistent()` / `.persist(bool)` | Keep the bar until it is dismissed. |
| `.dismissive()` / `.non_dismissive()` | Enable or disable swipe and close dismissal. |
| `.dismiss_direction(Md3SnackbarDismissDirection::Down \| Up \| Horizontal \| Vertical \| None)` | Set the swipe direction. `Down` is the default. |
| `.for_entity(entity)` | Send `Md3Dismissed` to this entity. |
| `.action_enabled(bool)` | Enable or disable the action. |
| `.bottom_inset_dp` | Add a bottom inset in dp. |
| `.elevation` | Override the surface elevation. |
| `.shape_radius_override` | Override the corner radius. |
| `.padding_override` | Override the content padding. |
| `.with_background_color` | Override the bar background colour. |
| `.with_foreground_color` | Override the foreground colour. |
| `.theme_data` | Apply snackbar theme data. |

## Behaviour

The default surface uses `InverseSurface` at elevation level `3` with `4 dp` corners. The message uses `InverseOnSurface`. The action uses `InversePrimary`.

A bar with an action stays on screen by default. It stays until the action is used or the bar is dismissed.

When the entrance finishes, the bar emits `Md3SnackbarShown`. Activating the action emits `Activate` on the action entity. It also emits `Md3Dismissed` with reason `Action`.

Call `spawn_with_content` to provide custom child content instead of a plain message.

The demo shows fixed and floating variants with action and close controls. It reports show and dismiss events in the status pill.

## Accessibility

The bar announces a polite status role.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3snackbar" title="Md3Snackbar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3snackbar)

## Try it

1. Use a trigger button: **Fixed + action**, **Fixed + close**, **Floating + action**, or **Floating + action + close**.
2. Activate the action (**Undo** or **View**) or the close icon.
3. Watch the exit transition. Check the status pill for the dismissal reason.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::Md3Theme;
use bevy_ui_material::components::communication::{Md3Snackbar, Md3SnackbarBehavior};

fn spawn_snackbar(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    Md3Snackbar::new("Draft saved")
        .with_behavior(Md3SnackbarBehavior::Floating)
        .with_action("Undo")
        .with_close_icon()
        .spawn(commands, parent, theme);
}
```
