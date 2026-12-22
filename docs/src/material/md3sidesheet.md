# Md3SideSheet

`Md3SideSheet` is a crate-specific edge docked surface for persistent or modal side content; it has no direct Flutter widget counterpart, borrowing the navigation drawer's 304 dp width and 16 dp interior corner radius while sharing the bottom-sheet state machine. Construct it with `Md3SideSheet::new()`, choose `.standard()` or `.modal()`, pick a logical edge with `.leading()` / `.trailing()` or `.placement(Md3SideSheetPlacement)`, and configure `.width(304.0)`, `.corner_radius_dp(16.0)`, `.detent(Md3SheetDetent)`, `.content(entity)`, `.spawn_with_content(...)`, or `.title(...)` before `.spawn(parent, theme)`.

Side sheets resize and reveal from their docked edge, support `.detent_fractions(...)`, and accept the same swipe-to-dismiss gesture as drawers. The drag handle is hidden by default (`drag_handle(false)`) for stable static rendering, while the surface itself remains draggable unless `.swipe_to_dismiss(false)` is set. Modal side sheets add a scrim with a default alpha of `0.32` (`barrier_alpha(0.32)`) and dismiss through `Md3Dismissed`; open state transitions and drag events mirror `Md3BottomSheet`, including `open_sheet` to re-present a hidden sheet. Placement resolves through the active layout direction or explicit `.rtl(true)` / `.direction(...)`.

Themes supply container, outline, and on-surface roles; `.clip(bool)` defaults to clipping on this widget, unlike bottom sheets. Modal sheets trap focus and the scrim carries a localised accessible label. The optional drag-handle strip sits at the interior (non-docked) edge, mirroring the Flutter gallery's side-sheet handle alignment. Known limitations: detents scale the configured width rather than the viewport height; and because the widget is crate-specific, motion and width defaults are deliberately documented rather than guaranteed Flutter parity.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3sidesheet" title="Md3SideSheet interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3sidesheet)

## Try it

Compare the standard-mode Leading sheet and the modal-mode Trailing sheet, drag or swipe sideways or use the handle to dismiss them, and use each sheet's Dismiss and Reopen buttons; the status pill reports opened, dismissed via ..., drag ended (closing or settled), dismiss requested, and reopening.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::containment::Md3SideSheet;
use bevy_ui_material::Md3Theme;

fn spawn_side_sheet(
    commands: &mut Commands,
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
) {
    let content = commands.spawn(Text::new("Details")).id();
    Md3SideSheet::new()
        .modal()
        .trailing()
        .width(280.0)
        .title("Inspector")
        .content(content)
        .spawn(parent, theme);
}
```
