# Md3SimpleDialog

`Md3SimpleDialog` is the option-list form of a Material Design 3 dialog. It is composed on top of `Md3Dialog`. Use it when the user must pick one option from a list.

## Usage

Build it with `Md3SimpleDialog::new()`. Add `.title(...)`. Attach options with `.option(Md3SimpleDialogOption::new(id, label))` or `.options([...])`. Then call `.spawn(parent, theme)`.

It reuses the normal dialog scrim, surface, focus trap, dismissal gates, and theming parameters.

## Options

| Method | Effect |
| --- | --- |
| `.title(...)` | Set the dialog title. The title stays pinned above the options. |
| `.option(Md3SimpleDialogOption::new(id, label))` | Attach one option. |
| `.options([...])` | Attach several options. |
| `.width` | Set the dialog width. |
| `.max_width` | Set the capped maximum width. |
| `.open` | Set whether the dialog is open. |
| `.dismissible` | Set whether the dialog can be dismissed. |
| `.barrier_color` | Set the barrier colour. |
| `.alignment` | Set the dialog alignment. |
| `.closes_dialog(false)` | Keep the dialog open when this option is activated. Options dismiss by default. |

Each `Md3SimpleDialogOption` carries a stable `id`. It also carries a visible label, a `selected` flag, a `disabled` flag, and a `closes_dialog` flag.

## Behaviour

- Selected options show a check glyph in a reserved leading slot.
- Activating any enabled option emits the stock `Activate` on its button.
- That button is identifiable through `Md3SimpleDialogOptionButton`.
- Activation triggers `Md3SimpleDialogSelected` on the dialog surface. It carries the option id and index.

- Options dismiss the dialog by default.
- Call `.closes_dialog(false)` when the host wants to update its own selection state and keep the list open.
- Options live in a scroll viewport below the pinned title.

- Row padding is 8 dp vertical and 24 dp horizontal.
- Long option lists scroll instead of overflowing the capped surface.

- The dialog uses `OnSurface` text and `primary` check glyphs. It uses themed surface roles.

## Accessibility

The dialog exposes option buttons as focusable controls. It reuses the normal dialog focus trap.

## Limitations

- The widget does not track a changing selection for you. The host repaints or respawns the options after `Md3SimpleDialogSelected`.
- The adaptive Cupertino variant is intentionally not provided here.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3simpledialog" title="Md3SimpleDialog interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3simpledialog)

## Try it

- Use `Open simple dialog`.
- Choose an enabled option such as `Treasury department` or `State department`.

- Read `Selected option "..." (#N)` in the status pill.
- Choose the non-closing option `Inspect only`. The dialog stays open.
- Try the disabled `Archived department` option.
- Dismiss with the scrim or Escape. You see the dismissal reason.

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
