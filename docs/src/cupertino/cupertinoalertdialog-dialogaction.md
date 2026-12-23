# CupertinoAlertDialog + DialogAction

`CupertinoAlertDialog` composes a title, message content, and `CupertinoDialogAction` buttons. Use it to ask the user to confirm an action or make a small choice.

## Usage

Build a dialog with `CupertinoAlertDialog::new()`. Set `.title(...)` and `.content(...)`, then add buttons with `.action(...)` or `.actions(...)`. Create each button with `CupertinoDialogAction::new(label)`, then spawn the dialog into its parent.

## Options

| Method | Effect |
| --- | --- |
| `title(...)` | Set the title |
| `content(...)` | Set the message content |
| `action(...)` / `actions(...)` | Add `CupertinoDialogAction` buttons |
| `barrier_color` | Set the barrier colour |
| `barrier_dismissible` | Dismiss from the barrier; default `false`, matching `showCupertinoDialog` |
| `inline_preview` | Settled preview without a barrier |
| `apply_safe_area` | Apply safe area; default `true` |
| `keyboard_inset` | Set the keyboard inset |
| `default_action(true)` | Semibold emphasis on a button |
| `destructive(true)` | Red text on a button |
| `enabled(bool)` | Enable or disable a button |

## Behaviour

- Action layout is automatic. Two or fewer actions start horizontal with a vertical hairline. Three or more actions start vertical with horizontal hairlines. After layout, a two-action row flips to vertical if labels overflow the dialog width.
- Activation emits `CupertinoDialogActionActivated` on the action entity.
- A barrier tap or Escape raises `RequestClose` and starts the reverse spring. `CupertinoAlertDialogDismissed` fires once when the exit settles at zero. The library never auto-despawns the dialog. The demo removes it when dismissal settles.
- The card uses the standard spring and a 1.3→1.0 entry scale. The card carries an elevated interface-level scope.

## Accessibility

- The card widens from 270 dp to 310 dp in accessibility text-scale mode.
- The card carries a localized alert label.
- Reduced motion snaps the transitions.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoalertdialog-dialogaction" title="CupertinoAlertDialog + DialogAction interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoalertdialog-dialogaction)

## Try it

- Use the **Two actions**, **Three actions**, and **Locked barrier** buttons to present each alert.
- Compare the horizontal two-action layout with the vertical three-action stack. Include the disabled **Remind Me Later** action, destructive **Delete Old Backups**, and semibold defaults in the comparison.
- Activate an action. The **Opened**, **Actions activated**, and last readouts update.
- Dismiss a dismissible alert with the barrier or Escape. **Dismissed** increments and the alert is removed. **Locked barrier** ignores barrier taps and Escape.
- Use **OK** to log its default activation.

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
