# Dismissible

`Dismissible` is the swipe-to-dismiss container. It is modeled on Flutter's `Dismissible`.

## Usage

`Dismissible::new()` creates a horizontally dismissible row. Attach `background` and `secondary_background` leave-behind slots with `Dismissible::background(...)` and `Dismissible::secondary_background(...)`.

## Options

| Method | Effect |
| --- | --- |
| `.direction(...)` | Accepts `Horizontal`, `Vertical`, `StartToEnd`, `EndToStart`, `Up`, `Down`, or `None`. The default is `DismissDirection::Horizontal`. |
| `.dismiss_threshold(...)` | Tunes how far a drag must travel. The default dismiss threshold is `0.4` (`DISMISS_THRESHOLD`). |
| `.dismiss_threshold_for(...)` | Tunes how far a drag must travel for a direction. |
| `.rtl(bool)` | Swaps start/end semantics. |
| `.text_direction(...)` | Swaps start/end semantics. |

## Behaviour

- The movement animation is `200 ms`. The resize animation is `300 ms`.
- Directional thresholds take precedence over the global value.
- The runtime also honors an ambient RTL `Node.direction`.
- The matching background slot is exposed while the row slides in that direction.
- Fling release velocity can dismiss before the threshold is crossed. The minimum is `700 px/s`.
- The row emits `DismissRequested` and `DismissibleDismissed`.
- Callbacks include:
  - `on_update(Entity, DismissUpdateDetails)`
  - `confirm_dismiss(Entity, DismissDirection) -> bool`, consulted after the movement animation completes.
  - `confirm_dismiss_deferred(...) -> Option<bool>` for asynchronous confirmation.
  - `on_resize`
  - `on_dismissed`

## Accessibility

- Provide text or icon cues in the background slots.
- Add semantic action alternatives. Do not rely only on swipe gestures.

## Limitations

- The runtime never hides or despawns the row itself. The host must remove it when dismissal completes.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-dismissible" title="Dismissible interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-dismissible)

## Try it

1. Swipe the row left (`EndToStart`) past its `0.35` threshold, or flick it quickly, to dismiss.
2. Release before the threshold to let it settle back.
3. On dismissal, the status line confirms the host removed the row after `DismissibleDismissed`. The host updates the status readout and despawns the row.
4. Reload the sample to restore the row.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{
    Container, DismissDirection, Dismissible, DismissibleDismissed, IntoUiElement, ParentElement,
    Styled, UiText,
};

fn spawn_dismissible(commands: &mut Commands, parent: Entity) {
    // EndToStart drags expose the secondary background; a primary
    // `background` is still required.
    let row = Dismissible::new()
        .direction(DismissDirection::EndToStart)
        .dismiss_threshold(0.4)
        .background(
            Container::new()
                .size_full()
                .bg(Color::srgb(0.75, 0.25, 0.25))
                .padding_xy(12.0, 0.0),
        )
        .secondary_background(
            Container::new()
                .size_full()
                .bg(Color::srgb(0.75, 0.25, 0.25))
                .padding_xy(12.0, 0.0),
        )
        .child(
            Container::new()
                .padding(12.0)
                .bg(Color::srgb(0.24, 0.27, 0.34))
                .child(UiText::new("Swipe left to dismiss")),
        )
        .spawn_into(commands, Some(parent));

    commands.entity(row).observe(
        |event: On<DismissibleDismissed>, mut commands: Commands| {
            commands.entity(event.entity).despawn();
        },
    );
}
```
