# CupertinoTextSelectionToolbar

`CupertinoTextSelectionToolbar` is the floating iOS text-selection action bar. Create it with `CupertinoTextSelectionToolbar::new(anchor)` where `anchor` is a `bevy::math::Rect` in logical pixels; the default action list is `Cut`, `Copy`, `Paste`, and `Select All` from `CupertinoTextSelectionActionKind`. Configure it with `anchor(rect)`, `actions(...)`, `action(kind)`, `retaining_allowed_with(TextSelectionPolicy)`, `prefer_above(bool)` (true places the bar above the anchor's top edge, false below), `screen_size(Vec2)` to clamp the anchor 8 dp from every viewport edge, `button_height`, `button_padding_x` (default 16 dp), `button_padding_y` (default 18 dp), and `border_radius`, then call `spawn(commands, parent, theme)`. The bar is labelled at 15 dp with -0.15 tracking, uses a translucent background with a rotated arrow pointing at the anchor's horizontal centre, draws hairline dividers between buttons, and fades in over a 125 ms linear transition with no scale component.

Activating a button emits `CupertinoTextSelectionAction { entity: toolbar, action }` on the toolbar entity and applies the action to the currently focused text field, resolved to its owning root. Clipboard access is optional: state edits and events still occur without a `Clipboard` resource. `Cut`/`Copy` are suppressed on secure fields, read-only fields drop editing actions, and disabled fields disable everything; `Undo` and `Redo` exist as opt-in actions for custom toolbars. A lifecycle pass automatically spawns and retires a toolbar for focused fields with live selections—using the mobile bar or `CupertinoDesktopTextSelectionToolbar` when a field opts into `CupertinoTextSelectionFormFactor::Desktop`—attaching it through an `OverlayPortal`, tracking the field rect each frame, and retiring it on selection collapse, focus loss, or Escape dismissal (`CupertinoTextSelectionToolbarDismissed`). Manually spawned bars are never touched by that pass.

The demo pairs a live mobile selection field and a desktop-form-factor field with a manual builder preview: a four-action Cut/Copy/Paste/Select All bar anchored to a synthetic selection rect.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotextselectiontoolbar" title="CupertinoTextSelectionToolbar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotextselectiontoolbar)

## Try it

Drag across the live mobile field to select text and show the automatic toolbar, teardrop handles, and loupe; press Escape or Collapse to retire them. Use Select 4 chars and Select all to spawn the toolbar programmatically, and click Cut, Copy, Paste, or Select All to see the action logged and the field state update. Compare the desktop field's vertical macOS-style menu with no handles or loupe, and try the floating builder preview, keeping the live field focused so its toolbar actions apply.

## Minimal example

```rust
use bevy::ecs::observer::On;
use bevy::math::{Rect, Vec2};
use bevy::prelude::*;
use bevy_ui_cupertino::components::text_inputs::{
    CupertinoTextSelectionAction, CupertinoTextSelectionActionKind,
    CupertinoTextSelectionToolbar,
};
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_toolbar(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let anchor = Rect::from_corners(Vec2::new(252.0, 100.0), Vec2::new(348.0, 116.0));
    let toolbar = CupertinoTextSelectionToolbar::new(anchor)
        .actions([
            CupertinoTextSelectionActionKind::Cut,
            CupertinoTextSelectionActionKind::Copy,
            CupertinoTextSelectionActionKind::Paste,
        ])
        .spawn(commands, parent, theme);
    commands.entity(toolbar).observe(
        |action: On<CupertinoTextSelectionAction>| info!("action: {:?}", action.action),
    );
}
```
