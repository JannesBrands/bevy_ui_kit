# OverlayHost + OverlayEntry

`OverlayHost` is the full-viewport top-layer container. It matches Flutter's `OverlayState`. `OverlayEntry` carries the lifecycle flags of one mounted entry.

## Usage

Call `OverlayHost::spawn(commands, parent)` to set up the host. It creates the node and entries for you.

If you insert an `OverlayHost` on a bare entity yourself, you must set these values:

- An absolute `100%` by `100%` `Node`
- `ZIndex(OVERLAY_HOST_Z_INDEX)`, which is `1000`
- `Pickable::IGNORE`

Entries must be children of the host, or reparented there. Only then can they join the `Children` reorder.

## Options

The host's `entries()` list is its bottom-to-top Z-order. Manage it with:

- `insert_entry`
- `insert_entry_at`
- `insert_entry_below`
- `insert_entry_above`
- `remove_entry`
- `bring_to_front`

Query it with `is_mounted` and `top_entry`.

`OverlayEntry::new()` defaults to `opaque: false`, `maintain_state: false`, and `needs_build: false`. Set them with `opaque(true)`, `maintain_state(true)`, or `mark_needs_build()`.

## Behaviour

- The `sync_overlay_host_entries_system` mirrors the entry list into the host's `Children` order.
- It applies Flutter-style occlusion. Walking top-down, entries at or above the first `opaque` entry stay onstage.
- Below it, entries with `maintain_state: false` are skipped. They get `Display::None` and `Pickable::IGNORE`. They are excluded from focus and accessibility, and their tickers are paused.
- Entries with `maintain_state: true` stay built and laid out. They are paused, unpickable, unfocusable, and hidden from assistive technology.
- Occlusion overrides are recorded in `OverlayOccludedNode`. They are restored when the entry returns onstage or leaves the host list.
- The sync clears `needs_build` flags. Hosts observe that flag to rebuild content imperatively.

## Accessibility

Keep focusable controls out of occluded entries. Make sure the topmost interactive layer is reachable.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-overlayhost-overlayentry" title="OverlayHost + OverlayEntry interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-overlayhost-overlayentry)

## Try it

- Click Show both to mount entries A then B. See opaque B occlude A in the status line.
- Click Entry A · click me when A is onstage to confirm clicks reach it.
- Click Bring A to front to reorder the stack, so A paints above B.
- Remove B and Remove A unmount entries.
- While A is still occluded below B, Remove A reports the refusal instead of removing it.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{
    Container, IntoUiElement, OverlayEntry, OverlayHost, ParentElement, Styled, UiText,
};

fn spawn_host(commands: &mut Commands, parent: Entity) -> Entity {
    let host = OverlayHost::spawn(commands, Some(parent));
    let entry = commands
        .spawn((
            OverlayEntry::new().opaque(false).maintain_state(true),
            Node::default(),
            ChildOf(host),
        ))
        .id();

    let mut entries = OverlayHost::new();
    entries.insert_entry(entry);
    commands.entity(host).insert(entries);

    Container::new()
        .padding(12.0)
        .child(UiText::new("Overlay entry"))
        .spawn_into(commands, Some(entry));
    host
}
```
