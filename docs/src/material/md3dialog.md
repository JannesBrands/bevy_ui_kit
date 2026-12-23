# Md3Dialog

`Md3Dialog` is the modal decision surface of Material Design 3. Use the basic layout for a centred dialog.

## Usage

Create a basic centred dialog with `Md3Dialog::new()`. Call `.full_screen()` for the edge-to-edge `Md3DialogKind::FullScreen` layout.

Chain the content and size methods below. Then call `.spawn(parent, theme)`.

Basic dialogs use these defaults:

- Minimum width `280 dp`. Maximum width is loose.
- Inset padding `24/40 dp`. Corners are `28 dp`.
- Safe area is on with `use_safe_area(true)`.

## Options

| Method | Effect |
| --- | --- |
| `.full_screen()` | Uses the edge-to-edge `Md3DialogKind::FullScreen` layout. |
| `.title(...)` | Sets the dialog title. |
| `.supporting_text(...)` | Sets the supporting text. |
| `.icon(Md3IconId)` | Sets the dialog icon. |
| `.actions([...])` | Sets the dialog actions. |
| `.scrollable(true)` | Enables scrolling. |
| `.width(dp)` | Sets the dialog width. |
| `.max_width(dp)` | Sets the maximum width. |
| `.alignment(Md3DialogAlignment)` | Sets the alignment. |
| `.inset_padding(...)` | Sets the inset padding. |
| `.id(...)` on `Md3DialogAction` | Sets the action id. |
| `.variant(Md3ButtonVariant::Filled)` on `Md3DialogAction` | Sets the action button variant. |
| `.disabled(true)` on `Md3DialogAction` | Disables the action. |
| `.closes_dialog(false)` on `Md3DialogAction` | Sets whether the action closes the dialog. |

## Behaviour

### Actions and dismissal

- Each `Md3DialogAction` defaults to a text button.
- An action emits `Md3DialogActionActivated` on the dialog. It then dismisses the dialog.
- `Md3DialogOpened` and `open_dialog` reopen a hidden dialog. They do not respawn it.
- `Md3DialogState` tracks open state. It also tracks independent `barrier_dismissible` and `escape_dismissible` gates.
- Escape and barrier activation respect their gates.
- For a Flutter-like route result, `show_dialog` and `show_dialog_with_outcome_channel` deliver `Md3DialogRouteOutcome` or `None` exactly once.

### Appearance and motion

- `Md3DialogClipBehavior` defaults to `Visible`.
- `Reduced Motion` snaps fades.

## Accessibility

- The surface traps focus.
- The surface labels the scrim.

## Limitations

- The recommended `560 dp` maximum width (`DIALOG_BASIC_MAX_WIDTH_DP`) is opt-in. It is not a default.
- The crate has no navigator. Hosts own route placement.
- The capture-less completion callback is a function pointer. This holds unless the outcome channel is used.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3dialog" title="Md3Dialog interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3dialog)

## Try it

- Use the `Open basic dialog`, `Open icon dialog`, and `Open full-screen dialog` buttons.
- Dismiss a dialog with the scrim or `Escape`.
- Activate its `Cancel` and `Confirm` actions.
- Read the status pill for opening, opened, action-activated, and dismissal-reason updates.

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
