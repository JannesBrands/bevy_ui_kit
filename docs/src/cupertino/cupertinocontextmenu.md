# CupertinoContextMenu

`CupertinoContextMenu` attaches a long-press context menu to an anchor preview. Use it to offer actions for a specific item or card, such as copy or delete actions.

## Usage

Create a menu with `CupertinoContextMenu::new(actions)`. At least one `CupertinoContextMenuAction` is required. Set the preview, then call `.spawn(commands, parent, theme)`. Spawning creates the anchor, the preview surface, and a hidden window-rooted `OverlayPortal` that holds the action sheet, so the scrim covers the viewport.

## Options

| Method | Effect |
| --- | --- |
| `CupertinoContextMenuAction::new(label)` | Create a menu action |
| `default_action()` | Mark the action as the default |
| `destructive()` | Mark the action as destructive |
| `trailing_icon(CupertinoIcon)` | Add a trailing icon to the action |
| `disabled(bool)` | Disable the action |
| `content` | Set custom action content |
| `preview(text)` | Set a text preview |
| `preview_content` / `child(CupertinoWidgetContent)` | Set arbitrary preview content |
| `preview_builder` | Host preview builder closure |
| `trigger(CupertinoContextMenuTrigger::LongPress \| SecondaryClick \| Both)` | Select opening gestures; long press is the default, secondary click is an opt-in desktop extension |
| `disabled` | Disable the menu |
| `width` | Set the width; 250 dp by default |
| `anchor_min_size_44` | Set the minimum anchor size to 44 |
| `enable_haptic_feedback` | Enable haptic feedback |

## Behaviour

- Opening runs a staged timeline from `Closed` through `Preview` (800 ms scale-up) and `Menu` (335 ms popup) to `Open`. The phases are exposed in `CupertinoContextMenuState` with `CupertinoContextMenuPhase` and `MenuDrag`.
- Selecting an action emits `CupertinoActivated` on the action entity. The menu does not auto-close.
- Escape, a scrim tap, or a downward swipe dismisses the menu without an event. A non-dismissing swipe springs back.
- The barrier is a 0.4-alpha scrim. Backdrop blur is deferred, not painted.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinocontextmenu" title="CupertinoContextMenu interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinocontextmenu)

## Try it

- Long-press or right-click the left **Boarding Pass** card (trigger **Both**) to open its `preview_builder` menu.
- Right-click the right **Report.pdf** card (trigger **SecondaryClick**) to open its `preview_content` menu.
- Choose an action. The **Action selection** log reports its count, label, and style (default, destructive, or standard). Disabled actions emit nothing.
- The sheet stays open after selection. Dismiss it with Escape, a scrim click, or a downward swipe.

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
