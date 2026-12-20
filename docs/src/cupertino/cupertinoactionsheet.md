# CupertinoActionSheet

`CupertinoActionSheet` presents a title, optional message, a column of `CupertinoActionSheetAction` rows, and an optional separated Cancel card. Build it with `new()`, `title`, `message`, `action`/`actions`, and `cancel(CupertinoActionSheetAction::new("Cancel"))`. Actions support `default_action(true)` for semibold emphasis, `destructive(true)` for red text, and `enabled(bool)`. The main card has a 12 dp corner radius, the Cancel card 14 dp and sits below an 8 dp gap, and actions are separated by 0.3 dp hairlines; content and actions each have their own scroll view for overflow.

Unlike the alert dialog, `barrier_dismissible` defaults to `true`, matching Flutter's modal-popup route; `barrier_color`, `inline_preview`, and `apply_safe_area` are available for embedding. Activation emits `CupertinoDialogActionActivated` on the action entity, and a press requests a selection haptic. Barrier tap or Escape starts the slide-down; `CupertinoActionSheetDismissed` fires once when it settles, and the library never auto-despawns the sheet (the demo removes it once dismissal settles). The root carries an elevated interface-level scope and localized barrier label. Safe-area padding, landscape width capping, and the top stop are recalculated live.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoactionsheet" title="CupertinoActionSheet interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoactionsheet)

## Try it

Use the Photo sheet, Actions only, and Locked barrier buttons to present each variant and compare destructive actions, the semibold default, and the disabled Print row. Choosing a regular, destructive, default, or cancel action logs its label and style; Cancel also starts the slide-down dismissal. Scrim and Escape dismiss only the dismissible sheets, incrementing Dismissed, while Locked barrier ignores them until you activate Cancel.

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
