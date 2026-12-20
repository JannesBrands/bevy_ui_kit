# InkWell

`InkWell` is the ink-feedback surface modeled on Flutter's `InkWell`. It shares the gesture callback set of `GestureDetector` (`on_tap`, `on_double_tap`, `on_long_press`, `on_hover`, the drag/pan/scale families, and the arena and hit-test options) but adds Material interaction conventions. `InkWell::new()` enforces a 48 dp minimum touch target (`MIN_TOUCH_TARGET_DP`), defaults to `HitTestBehavior::Opaque`, and tracks hover and pressed state in `InkWellInteraction` so design-system layers can paint state overlays without rewiring pointer input. Call `shrink_wrap()` to opt out of the padded minimum, or `min_size(px)`/`min_touch_target()` to raise it.

`InkWellInteraction` exposes `hovered`, `pressed`, `is_hovered()`, `is_pressed()`, and `state_layer_opacity()`, which returns `0.12` while pressed, `0.08` while hovered, and `0.0` when idle, matching Flutter's overlay defaults. The same observer set keeps `GestureState` and `InkWellInteraction` in sync, including pointer-out while pressed. It emits `GestureActivated` on primary click or focused Enter/Space, but the foundation layer paints no ripple or ink splash itself; Material components consume the interaction state and pressed marker to draw them. In the demo, hover, press, and release the well while watching the hovered/pressed readout and state-layer opacity update; clicking also increments the activation counter. Choose the surface fill and text colors from your theme's on-surface and primary roles so the state layer stays legible. Because an `InkWell` carries no button semantics by itself, attach `Semantics` when it represents an actionable control. Callbacks are stored as `Arc` closures and run outside ECS systems; use entity events when you need system queries.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-inkwell" title="InkWell interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-inkwell)

## Try it

Hover over the ink well, hold the primary button down, drag the pointer out while still holding, and release to watch the hovered and pressed fields and the state-layer opacity change in the readout. Click the well to increment the activation count.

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
