# CupertinoActionSheet

`CupertinoActionSheet` presents a title, an optional message, and a column of action rows. Use it to let the user choose one action from a list, with an optional separate Cancel action.

## Usage

Build a sheet with `CupertinoActionSheet::new()`. Set `.title(...)` and `.message(...)`, then add rows with `.action(...)` or `.actions(...)`. Add a separated Cancel card with `.cancel(CupertinoActionSheetAction::new("Cancel"))`, then spawn the sheet into its parent.

## Options

| Method | Effect |
| --- | --- |
| `title` | Set the title |
| `message` | Set the optional message |
| `action` / `actions` | Add `CupertinoActionSheetAction` rows |
| `cancel(CupertinoActionSheetAction::new("Cancel"))` | Add the optional separated Cancel card |
| `default_action(true)` | Semibold emphasis on an action |
| `destructive(true)` | Red text on an action |
| `enabled(bool)` | Enable or disable an action |
| `barrier_dismissible` | Dismiss from the barrier; defaults to `true` |
| `barrier_color`, `inline_preview`, `apply_safe_area` | Available for embedding |

## Behaviour

- The main card has a corner radius of 12 dp. The Cancel card has a corner radius of 14 dp and sits below an 8 dp gap. Actions are separated by 0.3 dp hairlines.
- Content and actions each have their own scroll view for overflow.
- Unlike the alert dialog, `barrier_dismissible` defaults to `true`. This matches Flutter's modal-popup route.
- Activation emits `CupertinoDialogActionActivated` on the action entity. A press requests a selection haptic.
- A barrier tap or Escape starts the slide-down. `CupertinoActionSheetDismissed` fires once when the sheet settles. The library never auto-despawns the sheet. The demo removes it once dismissal settles.
- The root carries an elevated interface-level scope and a localized barrier label.
- Safe-area padding, landscape width capping, and the top stop are recalculated live.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoactionsheet" title="CupertinoActionSheet interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoactionsheet)

## Try it

- Use the **Photo sheet**, **Actions only**, and **Locked barrier** buttons to present each variant.
- Compare destructive actions, the semibold default action, and the disabled **Print** row.
- Choose a regular, destructive, default, or cancel action. The demo logs its label and style. Cancel also starts the slide-down dismissal.
- Tap the scrim or press Escape. Only the dismissible sheets dismiss, and **Dismissed** increments. **Locked barrier** ignores them until you activate Cancel.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::{
    CupertinoActionSheet, CupertinoActionSheetAction,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_sheet(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    CupertinoActionSheet::new()
        .title("Choose a photo")
        .message("Select a source")
        .action(CupertinoActionSheetAction::new("Camera"))
        .action(CupertinoActionSheetAction::new("Delete").destructive(true))
        .cancel(CupertinoActionSheetAction::new("Cancel"))
        .spawn(commands, parent, theme);
}
```
