# Md3SimpleDialog

`Md3SimpleDialog` is the option-list form of a Material Design 3 dialog, composed on top of `Md3Dialog`. Build it with `Md3SimpleDialog::new()`, add `.title(...)`, then attach options via `.option(Md3SimpleDialogOption::new(id, label))` or `.options([...])` and call `.spawn(parent, theme)`. It reuses the normal dialog scrim, surface, focus trap, dismissal gates, and theming parameters such as `.width`, `.max_width`, `.open`, `.dismissible`, `.barrier_color`, and `.alignment`.

Each option carries a stable `id`, visible label, `selected` flag, `disabled` flag, and `closes_dialog` flag. Selected options show a check glyph in a reserved leading slot; activating any enabled option emits the stock `Activate` on its button (identifiable through `Md3SimpleDialogOptionButton`) and triggers `Md3SimpleDialogSelected` on the dialog surface with the option id and index. Options dismiss the dialog by default; call `.closes_dialog(false)` when the host wants to update its own selection state and keep the list open. Options live in a scroll viewport below the pinned title, using 8 dp vertical and 24 dp horizontal row padding.

The dialog uses `OnSurface` text, `primary` check glyphs, and themed surface roles, and exposes option buttons as focusable controls. Known limitations: the widget does not track a changing selection for you, so the host repaints or respawns the options after `Md3SimpleDialogSelected`; and the adaptive Cupertino variant is intentionally not provided here. Long option lists scroll instead of overflowing the capped surface.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3simpledialog" title="Md3SimpleDialog interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3simpledialog)

## Try it

Use Open simple dialog, choose an enabled option such as Treasury department, State department, or Inspect only (stays open), and read `Selected option "..." (#N)` in the status pill; confirm the non-closing option keeps the dialog open, try the disabled Archived department option, and dismiss with the scrim or Escape to see the dismissal reason.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::{Md3SimpleDialog, Md3SimpleDialogOption};
use bevy_ui_material::Md3Theme;

fn spawn_simple_dialog(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3SimpleDialog::new()
        .title("Select assignment")
        .options([
            Md3SimpleDialogOption::new("treasury", "Treasury"),
            Md3SimpleDialogOption::new("state", "State").selected(true),
        ])
        .spawn(parent, theme);
}
```
