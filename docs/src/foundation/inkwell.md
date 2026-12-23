# InkWell

`InkWell` is the ink-feedback surface modeled on Flutter's `InkWell`. Use it when a tap target needs hover and pressed state for a Material state overlay.

## Usage

`InkWell::new()` enforces a 48 dp minimum touch target (`MIN_TOUCH_TARGET_DP`) and defaults to `HitTestBehavior::Opaque`. It tracks hover and pressed state in `InkWellInteraction`, so design-system layers can paint state overlays without rewiring pointer input.

## Options

| Method | Effect |
| --- | --- |
| `.shrink_wrap()` | Opt out of the padded minimum. |
| `.min_size(px)` | Raise the minimum extent. |
| `.min_touch_target()` | Raise the minimum touch target. |
| Gesture callbacks | Shares the `GestureDetector` set: `on_tap`, `on_double_tap`, `on_long_press`, `on_hover`, the drag/pan/scale families, and the arena and hit-test options. |

## Behaviour

`InkWellInteraction` exposes `hovered`, `pressed`, `is_hovered()`, `is_pressed()`, and `state_layer_opacity()`.

- `state_layer_opacity()` returns `0.12` while pressed, `0.08` while hovered, and `0.0` when idle, matching Flutter's overlay defaults.
- The same observer set keeps `GestureState` and `InkWellInteraction` in sync, including pointer-out while pressed.
- It emits `GestureActivated` on primary click or focused Enter/Space.
- Callbacks are stored as `Arc` closures and run outside ECS systems. Use entity events when you need system queries.

In the demo, hover, press, and release the well while watching the hovered/pressed readout and state-layer opacity update. Clicking also increments the activation counter.

## Accessibility

Choose the surface fill and text colors from your theme's on-surface and primary roles so the state layer stays legible. An `InkWell` carries no button semantics by itself, so attach `Semantics` when it represents an actionable control.

## Limitations

The foundation layer paints no ripple or ink splash itself. Material components consume the interaction state and pressed marker to draw them.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-inkwell" title="InkWell interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-inkwell)

## Try it

1. Hover over the ink well.
2. Hold the primary button down.
3. Drag the pointer out while still holding.
4. Release to watch the hovered and pressed fields and the state-layer opacity change in the readout.
5. Click the well to increment the activation count.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{Container, InkWell, IntoUiElement, ParentElement, Styled, UiText};

fn spawn_ink_well(commands: &mut Commands, parent: Entity) {
    InkWell::new()
        .on_tap(|entity| info!("activated {entity:?}"))
        .child(
            Container::new()
                .padding_xy(16.0, 12.0)
                .bg(Color::srgb(0.30, 0.48, 0.82))
                .child(UiText::new("InkWell surface")),
        )
        .spawn_into(commands, Some(parent));
}
```
