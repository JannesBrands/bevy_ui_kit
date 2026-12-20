# Haptics

Bevy and winit expose no vibration API, so Cupertino widgets cannot trigger haptics directly. Instead, widgets emit the entity-scoped `CupertinoHapticRequested` event with a `CupertinoHapticKind` at the same sites Flutter calls `HapticFeedback`. The kinds are `Light`, `Selection` (the default), `Medium`, and `Heavy`: switches request light impacts; pickers, slider edge changes, dialog and action-sheet presses, and menu drag-enter request selection clicks; fast slider edge arrivals, refresh triggers, and scrollbar thumb presses request medium impacts; and context menus opt into a heavy tick with `enable_haptic_feedback(true)`. Emission is deliberately sparse, on index or velocity edges rather than per frame.

Hosts observe `On<CupertinoHapticRequested>` on the requesting widget or globally and map `kind` to a platform vibration, sound, or nothing at all. The event carries both `entity` and `kind`, and `CupertinoHapticRequested::new(entity, kind)` lets hosts or tests trigger requests manually. Because the crate has no hardware backend, the demo only logs requests; wiring real feedback is the host's responsibility on platforms that support it.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-haptics" title="Haptics interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-haptics)

## Try it

Press **Light impact**, **Selection click**, **Medium impact**, and **Heavy impact** to emit each `CupertinoHapticRequested` kind and watch the Host event log increment its counts and Last field. Toggle the `CupertinoSwitch` or step the divisions-5 `CupertinoSlider` to see widget-driven requests feed the same log; the host only records events because Bevy/winit exposes no vibration API.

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
