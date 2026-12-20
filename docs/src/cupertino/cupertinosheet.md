# CupertinoSheet

`CupertinoSheet` is a modal sheet with drag-to-dismiss, an optional drag handle, and a stacked-sheet model. `CupertinoSheet::new()` starts presented with `top_gap_ratio` 0.08, drag enabled, drag handle hidden, a transparent non-dismissible barrier, and safe-area padding on. Refine it with `top_gap_ratio` (clamped to 0.0–0.9), `enable_drag`, `show_drag_handle`, `barrier_dismissible`, `barrier_color`, `initially_presented`, `inline_preview`, `apply_safe_area`, `scroll_entity` (hands drags to the sheet only when a linked scroll view is at offset zero), and the convenience `title`/`row`/`rows` content builders. `spawn` creates a scrim and body under the parent and returns the body entity; `CupertinoSheetParts` exposes both.

`CupertinoSheetState` tracks `presented`, dragging offset, detent progress, upward stretch, and covered progress; call `present()` or `dismiss()` to drive it programmatically. `CupertinoSheetStack` reconciles every active sheet bottom-to-top and automatically scales and dims a covered sheet as the next one presents. A slow drag dismisses when remaining presentation falls below `SHEET_DISMISS_THRESHOLD`, or on a fast downward fling; Escape and scrim taps use their own reasons. `CupertinoSheetDismissed` fires with `CupertinoSheetDismissReason::{Escape, Scrim, Drag, Programmatic}` once the detent settles, and the library never auto-despawns the sheet (the demo removes a sheet once dismissal settles). Reduced motion snaps transitions.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinosheet" title="CupertinoSheet interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinosheet)

## Try it

Use the Show drag handle, Enable drag, and Barrier dismissible switches and the Top gap ratio choices (8%, 20%, 40%) to configure the next sheet, then press Present sheet or Present stacked sheets. Drag downward past the dismiss threshold or fling faster than two heights per second to dismiss with reason Drag, drag upward to stretch, and use Escape or the scrim when barrier dismissal is enabled. Read Presented, Dismissed, and last reason in the log; stacked sheets auto-link and scale the covered sheet toward 0.9165.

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
