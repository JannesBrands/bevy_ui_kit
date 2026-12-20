# CupertinoContextMenu

`CupertinoContextMenu::new(actions)` attaches a long-press context menu to an anchor preview; at least one `CupertinoContextMenuAction` is required. Each action is built with `CupertinoContextMenuAction::new(label)` and refined with `default_action()`, `destructive()`, `trailing_icon(CupertinoIcon)`, `disabled(bool)`, or custom `content`. The anchor preview comes from `preview(text)`, arbitrary `preview_content`/`child(CupertinoWidgetContent)`, or a host `preview_builder` closure. `trigger(CupertinoContextMenuTrigger::LongPress | SecondaryClick | Both)` selects the opening gestures — long press is the default, secondary click is an opt-in desktop extension — alongside `disabled`, `width` (250 dp default), `anchor_min_size_44`, and `enable_haptic_feedback`.

`spawn` creates the anchor, preview surface, and a hidden window-rooted `OverlayPortal` holding the action sheet, so the scrim covers the viewport. Opening runs a staged timeline from `Closed` through `Preview` (800 ms scale-up) and `Menu` (335 ms popup) to `Open`, exposed in `CupertinoContextMenuState` with `CupertinoContextMenuPhase` and `MenuDrag`. Selecting an action emits `CupertinoActivated` on the action entity without auto-closing; Escape, a scrim tap, or a downward swipe dismisses without an event, while a non-dismissing swipe springs back. The barrier is a 0.4-alpha scrim with backdrop blur deferred, not painted.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinocontextmenu" title="CupertinoContextMenu interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinocontextmenu)

## Try it

Long-press or right-click the left Boarding Pass card (trigger Both) to open its `preview_builder` menu, or right-click the right Report.pdf card (SecondaryClick) to open its `preview_content` menu. Choose an action and watch the Action selection log report its count, label, and style (default, destructive, or standard); disabled actions emit nothing. The sheet stays open after selection, so dismiss it with Escape, a scrim click, or a downward swipe.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::actions::{
    CupertinoContextMenu, CupertinoContextMenuAction, CupertinoContextMenuTrigger,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_menu(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    CupertinoContextMenu::new([
        CupertinoContextMenuAction::new("Copy"),
        CupertinoContextMenuAction::new("Delete").destructive(),
    ])
    .preview("Long press")
    .trigger(CupertinoContextMenuTrigger::Both)
    .spawn(commands, parent, theme);
}
```
