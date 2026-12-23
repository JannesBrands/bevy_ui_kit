# Haptics

How Cupertino widgets request haptic feedback. Bevy and winit have no vibration API, so widgets emit an event and the host decides what to do. This page describes the event, its kinds, and what each kind is used for.

## Usage

Widgets emit the entity-scoped `CupertinoHapticRequested` event with a `CupertinoHapticKind`. They emit it at the same sites where Flutter calls `HapticFeedback`.

Emission is sparse. It happens on index or velocity edges, not per frame.

Hosts observe `On<CupertinoHapticRequested>` on the requesting widget or globally. Map `kind` to a platform vibration, a sound, or nothing.

The event carries both `entity` and `kind`. `CupertinoHapticRequested::new(entity, kind)` lets hosts or tests trigger requests manually.

| Kind | Requested by |
| --- | --- |
| `Light` | Switches. |
| `Selection` (default) | Pickers, slider edge changes, dialog and action-sheet presses, and menu drag-enter. |
| `Medium` | Fast slider edge arrivals, refresh triggers, and scrollbar thumb presses. |
| `Heavy` | Context menus that opt in with `enable_haptic_feedback(true)`. |

## Limitations

- The crate has no hardware backend.
- The demo only logs requests.
- Wiring real feedback is the host's responsibility, on platforms that support it.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-haptics" title="Haptics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-haptics)

## Try it

- Press **Light impact**, **Selection click**, **Medium impact**, and **Heavy impact**. Each press emits one `CupertinoHapticRequested` kind. Watch the Host event log increment its counts and `Last` field.
- Toggle the `CupertinoSwitch` or step the divisions-5 `CupertinoSlider`. Both feed widget-driven requests into the same log.
- The host only records events. Bevy/winit exposes no vibration API.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};

fn setup(app: &mut App) {
    app.add_observer(|request: On<CupertinoHapticRequested>| {
        match request.kind {
            CupertinoHapticKind::Light => info!("light impact"),
            CupertinoHapticKind::Selection => info!("selection click"),
            CupertinoHapticKind::Medium => info!("medium impact"),
            CupertinoHapticKind::Heavy => info!("heavy impact"),
        }
    });
}
```
