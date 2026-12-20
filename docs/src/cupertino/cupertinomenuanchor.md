# CupertinoMenuAnchor

`CupertinoMenuAnchor` is an anchored iOS popover menu. Start with `CupertinoMenuAnchor::new(trigger)`—the trigger label renders with a trailing downward chevron and a 44 dp row height—then add entries with `item(label)` or `items(...)`. Configure it with `selected(index)` to place the checkmark initially, `disabled()`, `width(dp)`, `placement(OverlayAnchorPlacement)`, `consume_outside_taps(bool)` (default false), and `overlay_padding(dp)` (default 8 dp), then call `spawn(commands, parent, theme)`. By default the panel width follows Flutter's adaptive table: 250 dp on phones and 262 dp on tablets, expanding to 370 dp or 343 dp under large text. It paints on `tertiarySystemBackground` with a 13 dp radius, separator border, 8 dp shadow blur, and 44 dp item rows; the placement delegate flips the panel across the anchor midpoint and keeps the 8 dp attachment gap and viewport padding.

Runtime state on the menu root lives in `CupertinoMenuAnchorState` (`open`, `selected_index`, `active_index`, panel and portal handles). Opening and closing run spring animations, 337 ms with slight bounce forward and 409 ms critically damped in reverse. Tapping the scrim or pressing Escape dismisses the menu; `consume_outside_taps(true)` swallows that outside tap instead of letting it reach widgets underneath. Keyboard users move with arrows and `Home`/`End`, activate with `Enter`/`Space`, and can type-ahead match item prefixes (case-insensitive, with repeated-character cycling and a 500 ms timeout). Selecting an item moves the checkmark, closes the panel, triggers a selection haptic request, and emits `CupertinoMenuSelected { entity, index }` on the activated item entity. Disabled anchors dim the trigger and remove interaction and tab stops.

The demo shows a `Menu Anchor` menu (`Archive`, `Duplicate`, `Flag`) with `Archive` selected, a 200 dp `Sort By` menu with `Date` selected, a 16 dp padded `Document` menu that consumes outside taps, and a disabled `Unavailable` anchor that never opens. Readouts show each selected label and index.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinomenuanchor" title="CupertinoMenuAnchor interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinomenuanchor)

## Try it

Click a trigger or focus it and press `Enter`/`Space` to open a menu, then choose an item and watch the checkmark move and the status pill report the label and index. Reopen it and use the up/down arrows, `Home`/`End`, and typing letters for prefix type-ahead; press Escape or click outside to dismiss. Try the fixed 200 dp `Sort By` menu, the padded `Document` menu whose dismissing outside tap is consumed, and confirm the disabled `Unavailable` trigger cannot open and has no tab stop.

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
