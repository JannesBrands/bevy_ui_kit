# Md3SideSheet

`Md3SideSheet` is a crate-specific edge-docked surface for persistent or modal side content. It has no direct Flutter widget counterpart. Use it for side content docked to an edge.

## Usage

Construct it with `Md3SideSheet::new()`. Choose `.standard()` or `.modal()`. Call `.spawn(parent, theme)`.

For content, use `.content(entity)` or `.spawn_with_content(...)`.

## Options

| Method | Effect |
| --- | --- |
| `.standard()` | Use standard mode. |
| `.modal()` | Use modal mode. |
| `.leading()` / `.trailing()` | Pick a logical edge. |
| `.placement(Md3SideSheetPlacement)` | Pick the placement explicitly. |
| `.width(304.0)` | Set the width. The borrowed drawer width is 304 dp. |
| `.corner_radius_dp(16.0)` | Set the interior corner radius. The borrowed radius is 16 dp. |
| `.detent(Md3SheetDetent)` | Set the detent. |
| `.content(entity)` | Set the content entity. |
| `.spawn_with_content(...)` | Spawn with content. |
| `.title(...)` | Set the sheet title. |
| `.detent_fractions(...)` | Set the detent fractions. |
| `.drag_handle(false)` | Hide the drag handle. It is hidden by default. |
| `.swipe_to_dismiss(false)` | Stop swipe-to-dismiss on the surface. |
| `.barrier_alpha(0.32)` | Set the modal scrim alpha. The default is `0.32`. |
| `.clip(bool)` | Set clipping. It defaults to clipping on this widget. |
| `.rtl(true)` / `.direction(...)` | Resolve placement through layout direction. |

## Behaviour

- It borrows the navigation drawer's 304 dp width and 16 dp interior corner radius.
- It shares the bottom-sheet state machine.
- Side sheets resize and reveal from their docked edge.
- They support `.detent_fractions(...)`.

- They accept the same swipe-to-dismiss gesture as drawers.
- The drag handle is hidden by default, with `drag_handle(false)`, for stable static rendering.
- The surface itself remains draggable unless `.swipe_to_dismiss(false)` is set.

- Modal side sheets add a scrim. The default alpha is `0.32`.
- Modal sheets dismiss through `Md3Dismissed`.
- Open state transitions and drag events mirror `Md3BottomSheet`. This includes `open_sheet` to re-present a hidden sheet.

- Placement resolves through the active layout direction, or explicit `.rtl(true)` or `.direction(...)`.
- Themes supply container, outline, and on-surface roles.

- `.clip(bool)` defaults to clipping on this widget, unlike bottom sheets.
- The optional drag-handle strip sits at the interior, non-docked, edge. It mirrors the Flutter gallery side-sheet handle alignment.

## Accessibility

Modal sheets trap focus. The scrim carries a localised accessible label.

## Limitations

- Detents scale the configured width, not the viewport height.
- The widget is crate-specific. Its motion and width defaults are deliberately documented. Flutter parity is not guaranteed.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3sidesheet" title="Md3SideSheet interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3sidesheet)

## Try it

- Compare the standard-mode `Leading` sheet and the modal-mode `Trailing` sheet.
- Drag or swipe sideways, or use the handle, to dismiss them.
- Use each sheet `Dismiss` and `Reopen` buttons.
- Read the status pill. It reports opened, dismissed via ..., drag ended (closing or settled), dismiss requested, and reopening.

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
