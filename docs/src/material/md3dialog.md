# Md3Dialog

`Md3Dialog` is the modal decision surface of Material Design 3. Create it with `Md3Dialog::new()` for a basic centred dialog, or call `.full_screen()` for the edge-to-edge `Md3DialogKind::FullScreen` layout. Chain `.title(...)`, `.supporting_text(...)`, `.icon(Md3IconId)`, `.actions([...])`, `.scrollable(true)`, `.width(dp)`, `.max_width(dp)`, `.alignment(Md3DialogAlignment)`, and `.inset_padding(...)`, then call `.spawn(parent, theme)`. Basic dialogs default to a 280 dp minimum width, loose maximum width, 24/40 dp inset padding, 28 dp corners, and `use_safe_area(true)`.

Each `Md3DialogAction` defaults to a text button that emits `Md3DialogActionActivated` on the dialog and then dismisses it. Use `.id(...)`, `.variant(Md3ButtonVariant::Filled)`, `.disabled(true)`, or `.closes_dialog(false)` to customise that flow; `Md3DialogOpened` and `open_dialog` reopen a hidden dialog without respawning it. For a Flutter-like route result, `show_dialog` and `show_dialog_with_outcome_channel` deliver `Md3DialogRouteOutcome` or `None` exactly once. `Md3DialogState` tracks open state plus independent `barrier_dismissible` and `escape_dismissible` gates.

The surface traps focus and labels the scrim; Escape and barrier activation respect their gates, and Reduced Motion snaps fades. `Md3DialogClipBehavior` defaults to `Visible`. Note that the recommended 560 dp maximum width (`DIALOG_BASIC_MAX_WIDTH_DP`) is opt-in, not a default, and the crate has no navigator: hosts own route placement and the capture-less completion callback is a function pointer unless the outcome channel is used.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3dialog" title="Md3Dialog interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3dialog)

## Try it

Use the Open basic dialog, Open icon dialog, and Open full-screen dialog buttons, dismiss a dialog with the scrim or Escape, activate its Cancel and Confirm actions, and read the status pill for opening, opened, action-activated, and dismissal-reason updates.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::{Md3Dialog, Md3DialogAction};
use bevy_ui_material::{Md3ButtonVariant, Md3Theme};

fn spawn_dialog(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3Dialog::new()
        .title("Delete file?")
        .supporting_text("This action cannot be undone.")
        .actions([
            Md3DialogAction::new("Cancel"),
            Md3DialogAction::new("Delete")
                .variant(Md3ButtonVariant::Filled)
                .id("delete"),
        ])
        .spawn(parent, theme);
}
```
