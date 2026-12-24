# CupertinoTextSelectionToolbar

`CupertinoTextSelectionToolbar` is the floating iOS text-selection action bar. It shows actions such as `Cut` and `Copy` for the current selection. A lifecycle pass can show it automatically for a focused field.

## Usage

Create a bar manually with `CupertinoTextSelectionToolbar::new(anchor)`. The `anchor` is a `bevy::math::Rect` in logical pixels. Then call `spawn(commands, parent, theme)`.

The default actions are `Cut`, `Copy`, `Paste`, and `Select All`. They come from `CupertinoTextSelectionActionKind`.

A lifecycle pass can also manage the bar for a focused field. See Behaviour.

## Options

| Method | Effect |
|---|---|
| `anchor(rect)` | Sets the anchor rect. |
| `actions(...)` | Sets the action list. |
| `action(kind)` | Adds one action of the given kind. |
| `retaining_allowed_with(TextSelectionPolicy)` | Sets the retaining policy for allowed actions. |
| `prefer_above(bool)` | `true` places the bar above the anchor's top edge. `false` places it below. |
| `screen_size(Vec2)` | Clamps the anchor `8` dp from every viewport edge. |
| `button_height` | Sets the button height. |
| `button_padding_x` | Sets horizontal button padding. Default `16` dp. |
| `button_padding_y` | Sets vertical button padding. Default `18` dp. |
| `border_radius` | Sets the corner radius. |

## Behaviour

### Appearance

Labels use `15` dp text with `-0.15` tracking. The background is translucent. A rotated arrow points at the anchor's horizontal centre. Hairline dividers separate the buttons. The bar fades in over `125` ms with linear timing and no scale component.

### Actions

Activating a button emits `CupertinoTextSelectionAction { entity: toolbar, action }` on the toolbar entity. The action applies to the currently focused text field, resolved to its owning root.

- Clipboard access is optional. State edits and events still occur without a `Clipboard` resource.
- `Cut` and `Copy` are suppressed on secure fields.
- Read-only fields drop editing actions.
- Disabled fields disable everything.
- `Undo` and `Redo` are opt-in actions for custom toolbars.

### Automatic lifecycle

For focused fields with a live selection, a lifecycle pass spawns and retires a toolbar automatically. It uses the mobile bar by default.

A field that opts into `CupertinoTextSelectionFormFactor::Desktop` uses `CupertinoDesktopTextSelectionToolbar` instead. A selection does not open this menu. A secondary click opens it at the pointer. The click selects the word under the pointer, or keeps the selection if it is under the pointer. A primary click, an action, an edit, `Escape`, or focus loss closes the menu.

The pass attaches the bar through an `OverlayPortal`. It tracks the field rect each frame. It retires the bar on selection collapse, focus loss, or `Escape` dismissal with `CupertinoTextSelectionToolbarDismissed`. Manually spawned bars are never touched by that pass.

### Demo

The demo pairs a live mobile selection field and a desktop-form-factor field. It also has a manual builder preview. The preview is a four-action `Cut`/`Copy`/`Paste`/`Select All` bar anchored to a synthetic selection rect.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinotextselectiontoolbar" title="CupertinoTextSelectionToolbar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinotextselectiontoolbar)

## Try it

- Drag across the live mobile field to select text. The automatic toolbar, teardrop handles, and loupe appear.
- Press `Escape` or `Collapse` to retire them.
- Use `Select 4 chars` and `Select all` to spawn the toolbar programmatically.
- Click `Cut`, `Copy`, `Paste`, or `Select All`. See the action logged and the field state update.
- Click a word in the desktop field with the secondary button. The vertical macOS-style menu opens at the pointer, without handles or loupe.
- Try the floating builder preview. Keep the live field focused so its toolbar actions apply.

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
