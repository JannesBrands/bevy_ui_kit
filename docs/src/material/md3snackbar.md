# Md3Snackbar

`Md3Snackbar` is the transient feedback bar at the bottom of a surface. Start with `Md3Snackbar::new("Draft saved")`, which defaults to the `Fixed` behavior, dismissive swipe-down, and a 4-second visible duration. Use `.with_behavior(Md3SnackbarBehavior::Fixed | Floating)` or the `.fixed()` / `.floating()` shorthands for placement, `.with_action("Undo")` for an inline action, and `.with_close_icon()` or `.show_close_icon(bool)` for a trailing close affordance. Floating bars can be width-constrained with `.with_width(dp)`.

Configure lifecycle and input with `.with_duration(secs)`, `.persistent()` or `.persist(bool)`, `.dismissive()` / `.non_dismissive()`, `.dismiss_direction(Md3SnackbarDismissDirection::{Down, Up, Horizontal, Vertical, None})`, `.for_entity(entity)` to route `Md3Dismissed` to an entity, `.action_enabled(bool)`, and `.bottom_inset_dp`. Appearance overrides include `.elevation`, `.shape_radius_override`, `.padding_override`, `.with_background_color`, `.with_foreground_color`, and `.theme_data`. The default surface uses `InverseSurface` at elevation level 3 with 4 dp corners, an `InverseOnSurface` message, and an `InversePrimary` action; actions default to persistence until used or dismissed.

`spawn(commands, parent, theme)` creates a standalone bar that owns its teardown after the 250 ms exit, announces a polite status role, and emits `Md3SnackbarShown` when its entrance completes. Activating the action emits `Activate` on the action entity and `Md3Dismissed { reason: Action }`; `spawn_with_content` accepts custom child content. Use `Md3SnackbarQueue` when several bars must run in sequence.

The demo shows fixed/floating variants with action and close controls and reports show/dismiss events in the status pill.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3snackbar" title="Md3Snackbar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3snackbar)

## Try it

Use the trigger buttons (**Fixed + action**, **Fixed + close**, **Floating + action**, **Floating + action + close**) to show each snackbar variant. Activate its action (Undo or View) or close icon to watch the exit transition, and check how the status pill records the dismissal reason.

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
