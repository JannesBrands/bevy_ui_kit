# Md3BottomSheet

`Md3BottomSheet` presents supplemental content from the bottom edge of the viewport. `Md3BottomSheet::new()` starts as a standard, content-sized sheet with 28 dp top corners, a 640 dp width cap, and no visible drag handle, matching Flutter's `BottomSheet`. Switch presentation with `.modal()` or `.standard()`; modal sheets apply Flutter's 9/16 height cap unless `.scroll_controlled(true)` (`isScrollControlled`) lifts it, and `.max_fraction_height(...)`/`.max_height_dp(...)` set explicit constraints. Dragging only moves toward the docked edge: releasing past half the sheet height or with an outward fling dismisses it, otherwise it settles back open. The percentage-detent API (`.detent(Md3SheetDetent::{Hidden, Collapsed, Expanded})`, `.sizing(Md3SheetSizing::Fraction(...))`, `.detent_fractions(...)`) remains an explicit crate extension for fixed-fraction or multi-detent sheets. Attach pre-spawned content with `.content(entity)` or build it inline through `.spawn_with_content(...)`; `.title(...)`, `.drag_handle(true)`, `.enable_drag(bool)`, and `.swipe_to_dismiss(bool)` cover the remaining chrome.

Modal sheets place a blocking scrim above the page with a default alpha of `0.54` and trap focus; `SHEET_DISMISS_*` thresholds (half the measured sheet height, `700 dp/s` fling) govern dismissal. `Md3Dismissed` or `dismiss_sheet` hides a sheet, `Md3SheetOpened` or `open_sheet` animates it back, and `Md3SheetDragStarted` / `Md3SheetDragEnded` expose drag lifecycle events. For route-style use, `show_modal_bottom_sheet` and its outcome-channel variants deliver a completion outcome once. `Md3SheetState` exposes the current detent, drag offset, and measured extent.

Theming flows through `surfaceContainerLow`, `onSurface`, and `md3_bottom_sheet_theme` overrides; touch targets remain at least 48 dp. Bottom sheets default to `Visible` clipping. Known limitations: safe-area handling pads the bottom edge in this content-sized model, and `anchor_point` only narrows the sheet for obstructing display features. Reduced Motion snaps the enter and exit transitions.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3bottomsheet" title="Md3BottomSheet interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3bottomsheet)

## Try it

Compare the Standard sheet and Modal sheet, drag the handle or surface, swipe down to dismiss, and use each sheet's Dismiss and Reopen buttons; the status pill reports opened, dismissed via ..., drag ended (closing or settled), dismiss requested, and reopening.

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
