# Announcements & Semantics Actions

This sample covers the two runtime halves of foundation accessibility: live announcements and dispatched semantics actions. Use `announce` to announce a message without moving focus. Use action dispatch to turn accessibility requests into entity events.

## Announcements

Call `announce(&mut commands, entity, message, live)`.

Use `accesskit::Live::Polite` or `Live::Assertive`.

- `announce` models Flutter's `SemanticsService.sendAnnouncement` as a short-lived live-region override.
- It writes the message and politeness onto the entity's `AccessibilityNode`.
- It creates `Role::Status` when none exists.
- It records that state in an `AnnounceOverride`.
- It re-applies it each frame so same-frame property or merge rewrites cannot erase it.
- `sync_announce_overrides_system` restores the node's own label and live politeness after `ANNOUNCE_TTL_SECS` (`3.0` seconds).
- Re-announcing replaces it and restarts the timer.
- An empty message is a no-op.
- In the demo, `Announce status` and `Announce alert` call `announce` with politeness captured from a blurred hidden form field.
- Pressing announce before the live template initializes logs a still-initializing notice.

## Action dispatch

`handle_accessibility_action_requests` is registered by `UiFoundationPlugin`.

It translates AccessKit `ActionRequest` messages into entity events:

- `Click` becomes Bevy's `Activate`.
- `Focus` assigns input focus.
- Scroll requests target the nearest scroll root.
- Text selection or replacement applies to a `FormFieldState`.
- Ranged, value, disclosure, and custom requests emit `SemanticsIncrement`, `SemanticsDecrement`, `SemanticsSetValue`, `SemanticsExpand`, and `SemanticsCollapse`.
- They also emit `SemanticsCustomAction` with its `action_id`.
- They also emit `SemanticsScrollIntoView`.
- Preset custom actions (long press, dismiss, copy, cut, paste) use reserved ids `-1001` through `-1005`.
- Presets use builders like `long_press_action()`.
- In the demo, `Increment`, `Decrement`, `Set value`, and `Long-press` dispatch actions to `Volume` and `Display name`.
- The event log keeps the last four entries.

## Handling events

Handle these events with observers (`On<SemanticsIncrement>`, `On<SemanticsCustomAction>`, and so on).

Update widget state yourself.

## Limitations

- Requests with invalid payloads are dropped.
- Unsupported actions like `Blur`, tooltip, and context menus are dropped.
- `SemanticsScrollIntoView` carries only an optional hint.
- Announcements are a timed label override rather than a one-shot platform event.
- Custom action ids should avoid the reserved negative range outside presets.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-announcements-semantics-actions" title="Announcements & Semantics Actions interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-announcements-semantics-actions)

## Try it

- Press `Announce status` or `Announce alert` to log an `announce(...)` line.
- The live-region target text updates to `Last announcement: ...`.
- If pressed before the hidden live template has been focused and blurred, the log reports `announce: live template is still initializing`.
- Use `Increment`, `Decrement`, `Set value`, and `Long-press` to dispatch semantics actions against the `Volume` slider.
- The slider steps by `5` and is clamped to `0`–`100`.
- The `Display name` field is set to `Grace Hopper`.
- Read the event log for each `Semantics*` line.

## Minimal example

```rust
use accesskit::{Live, Role};
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::{SemanticsIncrement, announce};

#[derive(Resource, Default)]
struct Volume(f64);

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, UiFoundationPlugin))
        .init_resource::<Volume>()
        .add_systems(Startup, spawn_status)
        .add_observer(on_increment)
        .run();
}

fn spawn_status(mut commands: Commands) {
    let status = commands
        .spawn(
            SemanticsProperties::new(Role::Status)
                .label("Ready")
                .live(Live::Polite),
        )
        .id();
    announce(&mut commands, status, "Ready", Live::Polite);
}

fn on_increment(event: On<SemanticsIncrement>, mut volume: ResMut<Volume>) {
    volume.0 = (volume.0 + event.value.unwrap_or(1.0)).min(100.0);
    info!("Accessibility increment -> {}", volume.0);
}
```
