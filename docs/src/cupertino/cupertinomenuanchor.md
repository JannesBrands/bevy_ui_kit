# CupertinoMenuAnchor

`CupertinoMenuAnchor` is an anchored iOS popover menu.

Use it for a menu that opens from a trigger. The trigger label has a trailing downward chevron. The trigger row height is `44 dp`.

## Usage

Start with `CupertinoMenuAnchor::new(trigger)`. Add entries with `item(label)` or `items(...)`.

Call `.spawn(commands, parent, theme)` to spawn it.

Runtime state lives on the menu root in `CupertinoMenuAnchorState`. It holds `open`, `selected_index`, `active_index`, and the panel and portal handles.

## Options

| Method | Effect |
| --- | --- |
| `.item(label)` | Add one entry. |
| `.items(...)` | Add entries. |
| `.selected(index)` | Place the checkmark initially. |
| `.disabled()` | Disable the anchor. See `Behaviour`. |
| `.width(dp)` | Set the panel width. See `Behaviour` for the default. |
| `.placement(OverlayAnchorPlacement)` | Set the placement. |
| `.consume_outside_taps(bool)` | Consume outside taps. Default is `false`. |
| `.overlay_padding(dp)` | Set the overlay padding. Default is `8 dp`. |

## Behaviour

### Panel

- By default, width follows Flutter's adaptive table.
- Width is `250 dp` on phones and `262 dp` on tablets.
- Under large text, width expands to `370 dp` or `343 dp`.
- The panel paints on `tertiarySystemBackground`.
- Radius is `13 dp`. There is a separator border and an `8 dp` shadow blur.
- Item rows are `44 dp` high.
- The placement delegate flips the panel across the anchor midpoint.
- It keeps the `8 dp` attachment gap and viewport padding.

### Motion

Opening and closing run spring animations.

- Opening: `337 ms`, with a slight bounce, forward.
- Closing: `409 ms`, critically damped, in reverse.

### Interaction

- Tap the scrim or press `Escape` to dismiss the menu.
- With `consume_outside_taps(true)`, that outside tap is swallowed. It does not reach widgets underneath.
- Selecting an item moves the checkmark and closes the panel.
- Selecting an item triggers a selection haptic request.
- Selecting an item emits `CupertinoMenuSelected { entity, index }` on the activated item entity.

### Keyboard

- Use the arrow keys to move.
- Use `Home` and `End` to jump.
- Press `Enter` or `Space` to activate.
- Type-ahead matches item prefixes. It is case-insensitive.
- Repeated-character cycling is supported. The timeout is `500 ms`.

### Disabled state

A disabled anchor dims the trigger. It removes interaction and tab stops.

## Accessibility

- Keyboard users can move with arrows and `Home`/`End`.
- Keyboard users can activate with `Enter`/`Space`.
- A disabled anchor has no tab stop.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinomenuanchor" title="CupertinoMenuAnchor interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinomenuanchor)

## Try it

- The demo shows a `Menu Anchor` menu (`Archive`, `Duplicate`, `Flag`) with `Archive` selected.
- It also shows a `200 dp` `Sort By` menu with `Date` selected, a `16 dp` padded `Document` menu that consumes outside taps, and a disabled `Unavailable` anchor that never opens.
- Readouts show each selected label and index.
- Click a trigger, or focus it and press `Enter`/`Space`, to open a menu. Choose an item. The checkmark moves. The status pill reports the label and index.
- Reopen it. Use the up/down arrows, `Home`/`End`, and typing letters for prefix type-ahead.
- Press `Escape` or click outside to dismiss.
- Try the fixed `200 dp` `Sort By` menu and the padded `Document` menu. Its dismissing outside tap is consumed.
- Confirm the disabled `Unavailable` trigger cannot open. It has no tab stop.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::selection::CupertinoMenuAnchor;
use bevy_ui_cupertino::foundations::theme::CupertinoThemeData;

fn spawn_menu(commands: &mut Commands, parent: Entity, theme: &CupertinoThemeData) {
    let _menu = CupertinoMenuAnchor::new("Actions")
        .items(["Archive", "Duplicate", "Flag"])
        .selected(0)
        .consume_outside_taps(false)
        .spawn(commands, parent, theme);
}
```
