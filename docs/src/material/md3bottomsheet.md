# Md3BottomSheet

`Md3BottomSheet` presents supplemental content from the bottom edge of the viewport. `Md3BottomSheet::new()` starts as a standard, collapsed sheet with a 50 % viewport fraction, 28 dp top corners, a 640 dp width cap, and no visible drag handle. Switch presentation with `.modal()` or `.standard()`, set the resting height with `.detent(Md3SheetDetent::{Hidden, Collapsed, Expanded})`, refine snapping with `.detent_fractions(&[0.25, 0.5, 1.0])`, or opt into content sizing with `.sizing(Md3SheetSizing::Content)`. Attach pre-spawned content with `.content(entity)` or build it inline through `.spawn_with_content(...)`; `.title(...)`, `.drag_handle(true)`, `.enable_drag(bool)`, and `.swipe_to_dismiss(bool)` cover the remaining chrome.

Modal sheets place a blocking scrim above the page with a default alpha of `0.54` and trap focus; drag and fling settle across configured detents, with `SHEET_DISMISS_*` thresholds governing dismissal. `Md3Dismissed` or `dismiss_sheet` hides a sheet, `Md3SheetOpened` or `open_sheet` animates it back, and `Md3SheetDragStarted` / `Md3SheetDragEnded` expose drag lifecycle events. For route-style use, `show_modal_bottom_sheet` and its outcome-channel variants deliver a completion outcome once. `Md3SheetState` exposes the current detent, drag offset, and measured extent.

Theming flows through `surfaceContainerLow`, `onSurface`, and `md3_bottom_sheet_theme` overrides; touch targets remain at least 48 dp. Bottom sheets default to `Visible` clipping. Known limitations: safe-area handling pads the bottom edge in this percentage-detent model, `anchor_point` only narrows the sheet for obstructing display features, and the 9/16 content cap lifts only for scroll-controlled content. Reduced Motion snaps the enter and exit transitions.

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
