# Md3SnackbarQueue

`Md3SnackbarQueue` is the shared FIFO resource that shows one snackbar at a time. `Md3CommunicationPlugin` initialises it; call `queue.push(Md3Snackbar::new("Draft saved"))` to append an entry and receive its stable `u64` id. `current()` and `current_mut()` inspect the front entry, `len()` and `is_empty()` report size, and `contains(id)` checks membership. Remove entries with `dismiss(id)`, `dismiss_current()`, `dismiss_for_entity(entity)` (matching the entry's `.for_entity` target), `remove_waiting()` to drop everything behind the front, or `clear()` to empty the queue. `next_id()` previews the next assigned identifier.

The queue is strictly first-in, first-out; there is no priority field, so ordering is the order of `push` calls. `advance_snackbar_queue_system` advances only the front entry's timer, and only after its surface's entrance transition completes, emitting `Md3Dismissed` with `DismissReason::Programmatic` when it expires. Queue entries are cloneable string-based descriptions, so rich content via `Md3Snackbar::spawn_with_content` is available only for directly spawned standalone bars, not queued ones. Associate an entity with `.for_entity` when your own system needs to observe that dismissal.

The demo runs a real `Md3SnackbarQueue` with controls for Queue message, Queue second, Advance timer 5 s, Dismiss current, and Clear queue, while a readout reports the front entry, waiting count, and next id. The demo drives a local queue instance: its standalone front bar expires after its 4-second duration, and the local FIFO then shows the next entry automatically. The **Advance timer 5 s** control still expires the current entry immediately for quick manual stepping.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3snackbarqueue" title="Md3SnackbarQueue interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3snackbarqueue)

## Try it

Click **Queue message** or **Queue second** and watch only the front bar appear while the rest wait; it expires after 4 seconds and reveals the next entry. Use **Advance timer 5 s** or **Dismiss current** to move the FIFO forward immediately, then **Clear queue** to empty the queue and see the readout report front none.

## Minimal example

```rust
use bevy_ui_material::components::communication::{Md3Snackbar, Md3SnackbarQueue};

fn enqueue(queue: &mut Md3SnackbarQueue) {
    queue.push(
        Md3Snackbar::new("Draft saved")
            .with_duration(4.0)
            .persist(false),
    );
    queue.push(Md3Snackbar::new("Changes synced").with_action("View"));
}
```
