# CupertinoAlertDialog + DialogAction

`CupertinoAlertDialog` composes a title, message content, and `CupertinoDialogAction` buttons. Build it with `new()`, `title(...)`, `content(...)`, `action(...)` or `actions(...)`, plus `barrier_color`, `barrier_dismissible` (default `false`, matching `showCupertinoDialog`), `inline_preview` for settled previews without a barrier, `apply_safe_area` (default `true`), and `keyboard_inset`. Each `CupertinoDialogAction::new(label)` supports `default_action(true)` for semibold emphasis, `destructive(true)` for red text, and `enabled(bool)`.

Action layout is automatic: two or fewer actions start horizontal with a vertical hairline, three or more start vertical with horizontal hairlines, and the post-layout step flips a two-action row to vertical if labels overflow the dialog width. Activation emits `CupertinoDialogActionActivated` on the action entity. Barrier tap or Escape raises `RequestClose` and starts the reverse spring; `CupertinoAlertDialogDismissed` fires once when the exit settles at zero, and the library never auto-despawns the dialog (the demo removes it when dismissal settles). The card uses the standard spring and 1.3→1.0 entry scale, widens from 270 dp to 310 dp in accessibility text-scale mode, and carries an elevated interface-level scope plus a localized alert label. Reduced motion snaps the transitions.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoalertdialog-dialogaction" title="CupertinoAlertDialog + DialogAction interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoalertdialog-dialogaction)

## Try it

Use the Two actions, Three actions, and Locked barrier buttons to present each alert. Compare the horizontal two-action layout with the vertical three-action stack, including the disabled Remind Me Later action, destructive Delete Old Backups, and semibold defaults; activating an action updates the Opened, Actions activated, and last readouts. Dismiss the dismissible alerts via the barrier or Escape to increment Dismissed and remove the alert, while Locked barrier ignores barrier taps and Escape; use OK to log its default activation.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::{
    CupertinoAlertDialog, CupertinoDialogAction,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_alert(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    CupertinoAlertDialog::new()
        .title("Delete item?")
        .content("This action cannot be undone.")
        .action(CupertinoDialogAction::new("Cancel"))
        .action(CupertinoDialogAction::new("Delete").destructive(true))
        .barrier_dismissible(true)
        .spawn(commands, parent, theme);
}
```
