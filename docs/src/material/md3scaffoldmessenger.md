# Md3ScaffoldMessenger

`Md3ScaffoldMessenger` is the resource that queues Material Design 3 snackbars and presents them in a scaffold's snackbar host. `Md3NavigationPlugin` (included in `Md3Plugin`) initialises it and runs `sync_md3_scaffold_messenger_system`. Hosts enqueue a snackbar with `messenger.show(Md3Snackbar::new("Saved").with_action("Undo"))`, receiving a queue id; the sync spawns the queue front into the registered host. Register an explicit host entity with `register_host(entity)` (usually a scaffold's `snackbar_host_entity`), or leave it alone and the sync uses the first discovered `Md3ScaffoldState`'s snackbar host.

Queue control mirrors Flutter's messenger: `hide_current()` runs the exit transition before advancing, `remove_current()` despawns immediately, `clear()` drops waiting entries while hiding the current one, and `remove(id)` targets a queued id. Inspection helpers include `queued_len()`, `is_empty()`, `active_id()`, `active_surface()`, and `is_closing()`. Snackbars default to a fixed bottom bar, a 4-second display, 250 ms entrance, and swipe-down dismissal; adding `.with_action(...)` implies persistence until the action is used or the bar is dismissed. `.with_duration(seconds)`, `.persistent()`, `.floating()`, `.show_close_icon(true)`, and `.for_entity(entity)` adjust behaviour and dismissal observers. Dismissals arrive as `Md3Dismissed` with `DismissReason::Programmatic` or `Action`.

Hosted snackbars announce their message through a status role and expose focusable action controls. Known limitations: delivery is deliberately singular — only one host receives the queue at a time, unlike Flutter's presentation on every scaffold; entries shown before a host exists simply wait at the front; and banner hosting is not part of this messenger.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3scaffoldmessenger" title="Md3ScaffoldMessenger interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3scaffoldmessenger)

## Try it

Use Show snackbar, Show floating with action and close, and Queue another to enqueue snackbars, activate the Undo or View action or the close icon, and use Hide current, Remove current, and Clear queue to compare exit, immediate, and cleared behaviour; status reports queued ids and counts, `Snackbar shown by messenger`, and `Snackbar dismissed via ...`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::communication::Md3Snackbar;
use bevy_ui_material::components::navigation::Md3ScaffoldMessenger;

fn show_snackbar(mut messenger: ResMut<Md3ScaffoldMessenger>) {
    messenger.show(Md3Snackbar::new("Saved").with_action("Undo"));
}
```
