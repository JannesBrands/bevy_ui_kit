# Md3BottomSheet

`Md3BottomSheet` presents supplemental content from the bottom edge of the viewport. Use it for extra content or choices that slide in from the bottom.

## Usage

`Md3BottomSheet::new()` starts as a standard, content-sized sheet. Attach pre-spawned content with `.content(entity)`, or build it inline with `.spawn_with_content(...)`.

## Options

| Method | Effect |
|---|---|
| `.modal()`, `.standard()` | Choose modal or standard presentation. |
| `.scroll_controlled(true)` | Lift the modal height cap (`isScrollControlled`). |
| `.max_fraction_height(...)` | Set an explicit fraction height cap. |
| `.max_height_dp(...)` | Set an explicit height cap in dp. |
| `.detent(...)`, `.sizing(...)`, `.detent_fractions(...)` | Use fixed fractions or multiple detents. |
| `.content(entity)` | Attach pre-spawned content. |
| `.title(...)` | Set the sheet title. |
| `.drag_handle(true)` | Show the drag handle. |
| `.enable_drag(bool)` | Enable or disable dragging. |
| `.swipe_to_dismiss(bool)` | Enable or disable swipe-to-dismiss. |

## Behaviour

`Md3BottomSheet::new()` is standard and content-sized. Top corners are `28 dp`. Width caps at `640 dp`. No drag handle shows by default. This matches Flutter's `BottomSheet`.

Modal sheets cap height at `9/16` unless `.scroll_controlled(true)` lifts the cap. `.max_fraction_height(...)` and `.max_height_dp(...)` set explicit constraints.

Dragging moves only toward the docked edge. Release past half the sheet height dismisses the sheet. An outward fling also dismisses it. Otherwise the sheet settles back open.

The percentage-detent API is an explicit crate extension for fixed-fraction or multi-detent sheets. Use `.detent(Md3SheetDetent::Hidden)`, `Collapsed`, or `Expanded`. Use `.sizing(Md3SheetSizing::Fraction(...))` and `.detent_fractions(...)`.

Modal sheets place a blocking scrim above the page. Default alpha is `0.54`. Dismissal follows the `SHEET_DISMISS_*` thresholds: half the measured sheet height, and a `700 dp/s` fling.

`Md3Dismissed` or `dismiss_sheet` hides a sheet. `Md3SheetOpened` or `open_sheet` animates it back. `Md3SheetDragStarted` and `Md3SheetDragEnded` report the drag lifecycle.

For route-style use, `show_modal_bottom_sheet` and its outcome-channel variants deliver a completion outcome once. `Md3SheetState` exposes the current detent, drag offset, and measured extent.

Theming uses `surfaceContainerLow`, `onSurface`, and `md3_bottom_sheet_theme` overrides. Sheets default to `Visible` clipping. Reduced Motion snaps the enter and exit transitions.

## Accessibility

Modal sheets trap focus. Touch targets stay at least `48 dp`.

## Limitations

- Safe-area handling pads the bottom edge in this content-sized model.
- `anchor_point` only narrows the sheet for obstructing display features.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3bottomsheet" title="Md3BottomSheet interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3bottomsheet)

## Try it

- Compare the Standard sheet and Modal sheet.
- Drag the handle or surface. Swipe down to dismiss.
- Use each sheet's `Dismiss` and `Reopen` buttons.
- The status pill reports opened, dismissed via ..., drag ended (closing or settled), dismiss requested, and reopening.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::Md3BottomSheet;
use bevy_ui_material::Md3Theme;

fn spawn_sheet(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3BottomSheet::new()
        .modal()
        .title("Filters")
        .drag_handle(true)
        .spawn_with_content(parent, theme, |content, _sheet| {
            content.spawn(Text::new("Sheet content"));
        });
}
```
