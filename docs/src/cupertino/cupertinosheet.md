# CupertinoSheet

`CupertinoSheet` is a modal sheet with drag-to-dismiss. It has an optional drag handle and supports stacked sheets. Use it for content the user must deal with before returning to the screen behind it.

## Usage

Create a sheet with `CupertinoSheet::new()`.

By default it starts presented. The default `top_gap_ratio` is `0.08`. Drag is enabled and the drag handle is hidden. The barrier is transparent and not dismissible. Safe-area padding is on.

Call `spawn` to create the sheet under a parent. `spawn` creates a scrim and a body. It returns the body entity. `CupertinoSheetParts` exposes both the scrim and the body.

## Options

| Method | Effect |
|---|---|
| `top_gap_ratio` | Sets the top gap. Clamped to `0.0`–`0.9`. |
| `enable_drag` | Enables drag to dismiss. |
| `show_drag_handle` | Shows the drag handle. |
| `barrier_dismissible` | Lets a barrier tap dismiss the sheet. |
| `barrier_color` | Sets the barrier colour. |
| `initially_presented` | Sets whether the sheet starts presented. |
| `inline_preview` | Sets inline preview mode. |
| `apply_safe_area` | Controls safe-area padding. |
| `scroll_entity` | Hands drags to the sheet only when a linked scroll view is at offset `0`. |
| `title` / `row` / `rows` | Convenience builders for title and row content. |

## Behaviour

### State

`CupertinoSheetState` tracks `presented`, the dragging offset, detent progress, upward stretch, and covered progress. Call `present()` or `dismiss()` to drive the sheet from code.

### Stacked sheets

`CupertinoSheetStack` reconciles every active sheet from bottom to top. When a new sheet presents, the covered sheet scales and dims automatically.

### Dismissal

- A slow drag dismisses the sheet when remaining presentation falls below `SHEET_DISMISS_THRESHOLD`.
- A fast downward fling also dismisses the sheet.
- `Escape` and scrim taps dismiss the sheet with their own reasons.
- `CupertinoSheetDismissed` fires once the detent settles. It carries a `CupertinoSheetDismissReason::{Escape, Scrim, Drag, Programmatic}` value.
- Reduced motion snaps the transitions.

The library never despawns the sheet for you. The demo removes a sheet once dismissal settles. Your code must do the same cleanup.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinosheet" title="CupertinoSheet interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinosheet)

## Try it

- Use the `Show drag handle`, `Enable drag`, and `Barrier dismissible` switches to configure the next sheet. Also use the `Top gap ratio` choices (`8%`, `20%`, `40%`).
- Press `Present sheet` or `Present stacked sheets`.
- Drag downward past the dismiss threshold to dismiss with reason `Drag`. A fling faster than two heights per second also dismisses the sheet.
- Drag upward to stretch the sheet.
- Use `Escape` or the scrim when barrier dismissal is enabled.
- Read `Presented`, `Dismissed`, and the last reason in the log. Stacked sheets link automatically. The covered sheet scales toward `0.9165`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::containment::CupertinoSheet;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_sheet(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let body = CupertinoSheet::new()
        .top_gap_ratio(0.1)
        .show_drag_handle(true)
        .enable_drag(true)
        .barrier_dismissible(true)
        .title("Filters")
        .rows(["Recent", "Favorites"])
        .spawn(commands, parent, theme);
    let _ = body;
}
```
