# Dismissible

`Dismissible` is the swipe-to-dismiss container modeled on Flutter's `Dismissible`. `Dismissible::new()` creates a horizontally dismissible row with `DismissDirection::Horizontal`, a `0.4` dismiss threshold (`DISMISS_THRESHOLD`), a `200 ms` movement animation, and a `300 ms` resize animation; `direction(...)` accepts `Horizontal`, `Vertical`, `StartToEnd`, `EndToStart`, `Up`, `Down`, or `None`, and `dismiss_threshold(...)` or `dismiss_threshold_for(...)` tune how far a drag must travel. Directional thresholds take precedence over the global value. `rtl(bool)` or `text_direction(...)` swap start/end semantics, and the runtime also honors an ambient RTL `Node.direction`.

Attach `background` and `secondary_background` leave-behind slots with `Dismissible::background(...)` and `Dismissible::secondary_background(...)`; the matching slot is exposed while the row slides in that direction. Callbacks include `on_update(Entity, DismissUpdateDetails)`, `confirm_dismiss(Entity, DismissDirection) -> bool` (consulted after the movement animation completes), `confirm_dismiss_deferred(...) -> Option<bool>` for asynchronous confirmation, `on_resize`, and `on_dismissed`. The row emits `DismissRequested` and `DismissibleDismissed`, and the runtime never hides or despawns the row itself: the host must remove it when dismissal completes. Fling release velocity (`700 px/s` minimum) can dismiss before the threshold is crossed. In the demo, drag or fling the row left past its 0.35 threshold; when `DismissibleDismissed` fires, the host updates the status readout and despawns the row. Provide text or icon cues in the background slots and add semantic action alternatives rather than relying only on swipe gestures.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-dismissible" title="Dismissible interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-dismissible)

## Try it

Swipe the row left (EndToStart) past its 0.35 threshold or flick it quickly to dismiss; releasing before the threshold lets it settle back. On dismissal the status line confirms the host removed the row after `DismissibleDismissed`; reload the sample to restore the row.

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
