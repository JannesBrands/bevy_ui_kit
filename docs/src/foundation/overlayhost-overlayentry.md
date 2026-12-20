# OverlayHost + OverlayEntry

`OverlayHost` is the full-viewport top-layer container (Flutter's `OverlayState`), and `OverlayEntry` carries one mounted entry's lifecycle flags. Inserting an `OverlayHost` on a bare entity requires an absolute `100%` by `100%` `Node`, `ZIndex(OVERLAY_HOST_Z_INDEX)` (`1000`), and `Pickable::IGNORE`; `OverlayHost::spawn(commands, parent)` sets these up explicitly. The host's `entries()` list is its bottom-to-top Z-order: manage it with `insert_entry`, `insert_entry_at`, `insert_entry_below`, `insert_entry_above`, `remove_entry`, and `bring_to_front`, and query with `is_mounted` and `top_entry`. `OverlayEntry::new()` defaults to `opaque: false`, `maintain_state: false`, and `needs_build: false`; use `opaque(true)`, `maintain_state(true)`, or `mark_needs_build()` as appropriate.

`sync_overlay_host_entries_system` mirrors the entry list into the host's `Children` order and applies Flutter-style occlusion: walking top-down, entries at or above the first `opaque` entry stay onstage. Entries below it with `maintain_state: false` are skipped—hidden with `Display::None`, `Pickable::IGNORE`, excluded from focus and accessibility, and tickers paused—while `maintain_state: true` entries stay built and laid out but paused, unpickable, unfocusable, and hidden from assistive technology. Occlusion overrides are recorded in `OverlayOccludedNode` and restored when the entry returns onstage or leaves the host list. The sync clears `needs_build` flags; hosts observe that flag to rebuild content imperatively. In the demo, click Show both to mount A then B (opaque B hides A), click Bring A to front to paint A above B, click Remove B or Remove A to unmount entries, and try Remove A while occluded to see the refusal until A is on top. Click Entry A · click me when A is onstage to see the overlay-host click report. Entries must be children of the host, or reparented there, to participate in the `Children` reorder. Keep focusable controls out of occluded entries and ensure the topmost interactive layer is reachable.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-overlayhost-overlayentry" title="OverlayHost + OverlayEntry interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-overlayhost-overlayentry)

## Try it

Click Show both to mount entries A then B and see opaque B occlude A in the status line, click Entry A · click me when A is onstage to confirm clicks reach it, and click Bring A to front to reorder the stack so A paints above B. Remove B and Remove A unmount entries; while A is still occluded below B, Remove A reports the refusal instead of removing it.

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
