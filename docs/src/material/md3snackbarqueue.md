# Md3SnackbarQueue

`Md3SnackbarQueue` shows one snackbar at a time, in the order you add them. Use it when several messages must appear one after another.

## Usage

`Md3CommunicationPlugin` creates the queue resource for you. Call `queue.push(Md3Snackbar::new("Draft saved"))` to add an entry. It returns a stable `u64` id for that entry.

Use `.for_entity(entity)` on the snackbar when your own system needs to observe its dismissal.

## Options

| Method | Effect |
| --- | --- |
| `current()` / `current_mut()` | Inspect the front entry. |
| `len()` / `is_empty()` | Report the queue size. |
| `contains(id)` | Check whether an id is in the queue. |
| `dismiss(id)` | Remove the entry with this id. |
| `dismiss_current()` | Remove the front entry. |
| `dismiss_for_entity(entity)` | Remove the entry whose `.for_entity` target matches. |
| `remove_waiting()` | Drop everything behind the front entry. |
| `clear()` | Empty the whole queue. |
| `next_id()` | Preview the next id that will be assigned. |

## Behaviour

The queue is strictly first-in, first-out. There is no priority field. Order is the order of `push` calls.

`advance_snackbar_queue_system` advances only the front entry's timer. It starts only after that entry's entrance transition completes. On expiry it emits `Md3Dismissed` with `DismissReason::Programmatic`.

The demo runs a real `Md3SnackbarQueue`. Its controls are **Queue message**, **Queue second**, **Advance timer 5 s**, **Dismiss current**, and **Clear queue**. A readout reports the front entry, waiting count, and next id.

The demo drives a local queue instance. Its standalone front bar expires after `4` seconds. The local queue then shows the next entry automatically. **Advance timer 5 s** still expires the current entry at once.

## Limitations

Queue entries are cloneable, string-based descriptions. Rich content from `Md3Snackbar::spawn_with_content` works only for directly spawned standalone bars. It is not available for queued bars.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3snackbarqueue" title="Md3SnackbarQueue interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3snackbarqueue)

## Try it

1. Click **Queue message** or **Queue second**. Only the front bar appears. The rest wait.
2. Wait `4` seconds, or click **Advance timer 5 s** or **Dismiss current** to move the queue forward at once.
3. Click **Clear queue**. The queue empties and the readout reports front `none`.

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
