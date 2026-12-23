# Md3ScaffoldMessenger

`Md3ScaffoldMessenger` is the resource that queues Material Design 3 snackbars. It presents them in a scaffold snackbar host. Use it to show queued snackbar messages.

## Usage

`Md3NavigationPlugin`, included in `Md3Plugin`, initialises it. It also runs `sync_md3_scaffold_messenger_system`.

Enqueue a snackbar with `messenger.show(Md3Snackbar::new("Saved").with_action("Undo"))`. You receive a queue id.

Register an explicit host entity with `register_host(entity)`. Usually this is a scaffold `snackbar_host_entity`. Or leave it alone. The sync then uses the first discovered `Md3ScaffoldState` snackbar host. It spawns the queue front into the registered host.

## Options

| Method | Effect |
| --- | --- |
| `hide_current()` | Run the exit transition before advancing the queue. |
| `remove_current()` | Despawn the current snackbar immediately. |
| `clear()` | Drop waiting entries. Hide the current one. |
| `remove(id)` | Target a queued id. |
| `queued_len()` | Return the number of queued entries. |
| `is_empty()` | Return whether the queue is empty. |
| `active_id()` | Return the active queue id. |
| `active_surface()` | Return the active surface. |
| `is_closing()` | Return whether the current snackbar is closing. |
| `.with_duration(seconds)` | Set how long the snackbar shows. |
| `.persistent()` | Keep the snackbar until dismissal. |
| `.floating()` | Show the snackbar as floating. |
| `.show_close_icon(true)` | Show the close icon. |
| `.for_entity(entity)` | Adjust behaviour and dismissal observers for an entity. |

## Behaviour

- Queue control mirrors Flutter messenger behaviour.
- Snackbars default to a fixed bottom bar.
- They default to a 4-second display.
- They default to a 250 ms entrance.
- They default to swipe-down dismissal.

- Adding `.with_action(...)` implies persistence until the action is used or the bar is dismissed.
- Dismissals arrive as `Md3Dismissed`.
- The reason is `DismissReason::Programmatic` or `Action`.

## Accessibility

Hosted snackbars announce their message through a status role. They expose focusable action controls.

## Limitations

- Delivery is deliberately singular. Only one host receives the queue at a time. This differs from Flutter presentation on every scaffold.
- Entries shown before a host exists wait at the front.
- Banner hosting is not part of this messenger.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3scaffoldmessenger" title="Md3ScaffoldMessenger interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3scaffoldmessenger)

## Try it

- Use `Show snackbar`, `Show floating with action and close`, and `Queue another` to enqueue snackbars.

- Activate the `Undo` or `View` action, or the close icon.
- Use `Hide current`, `Remove current`, and `Clear queue`. Compare exit, immediate, and cleared behaviour.
- Read the status. It reports queued ids and counts, `Snackbar shown by messenger`, and `Snackbar dismissed via ...`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::communication::Md3Snackbar;
use bevy_ui_material::components::navigation::Md3ScaffoldMessenger;

fn show_snackbar(mut messenger: ResMut<Md3ScaffoldMessenger>) {
    messenger.show(Md3Snackbar::new("Saved").with_action("Undo"));
}
```
