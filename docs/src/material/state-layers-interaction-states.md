# State Layers & Interaction States

Every interactive Material surface shares one interaction model. `Md3InteractionState` carries independent `disabled`, `hovered`, `focused`, `pressed`, `dragged`, `selected`, and `error` flags. `state_layer_alpha()` delegates to `StateLayerTokens::opacity_for`, which resolves at most one translucent state layer using Material's priority order: disabled (`0.0`), dragged (`0.16`), pressed (`0.10`), hovered (`0.08`), focused (`0.10`), then enabled (`0.0`). Disabled widgets instead dim content to `0.38` opacity and containers to `0.12`, exposed through `content_alpha()` and `container_alpha()`. `StateLayerAlphas` lets plain `InkWell` surfaces substitute their lower hover and higher focus alphas while keeping the same precedence.

The runtime fade is `Md3StateLayerFade`, attached next to an `Md3RippleState`. It interpolates the layer opacity over `HOVER_STATE_FADE_SECS` (`50 ms`) for hover and focus and `PRESSED_STATE_FADE_SECS` (`200 ms`) for press, supports per-state tokens or explicit tints, and resolves them through `Md3ResolvedStateTint`. Component themes use `Md3StateProperty<T>`, which stores one optional value per interaction state plus a default and resolves `disabled > error > selected > pressed > dragged > hovered > focused > default`; `resolve_state_property` and `resolve_token` implement the widget-over-theme fallback chain.

The demo lets you toggle hovered, focused, pressed, dragged, selected, disabled, and error flags independently or in combination, with `Reset` clearing them, and shows the resulting state-layer opacity, content/container alpha, fade target, and fade duration. A token strip lists hover, focus, pressed, dragged, and disabled content/container values, and the status pill reflects the last toggle. The priority order is visible when hover and focus are both active: hover wins. Reduced Motion scales new fades to five percent duration.

## Interactive demo

<iframe src="../../demo/material/?sample=material-state-layers-interaction-states" title="State Layers & Interaction States interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-state-layers-interaction-states)

## Try it

Toggle hovered, focused, pressed, dragged, selected, disabled, and error in different combinations, then use `Reset` to clear them. Watch which opacity the priority resolver selects and compare the fade duration for hover versus press, then toggle reduced motion to see fades scale to five percent.

## Minimal example

```rust
use bevy_ui_material::foundations::state_layer::StateLayerTokens;
use bevy_ui_material::{Md3InteractionState, Md3StateLayerFade};

let mut state = Md3InteractionState::new();
state.hovered = true;
assert_eq!(state.state_layer_alpha(), StateLayerTokens::HOVER);
state.focused = true;
assert_eq!(state.state_layer_alpha(), StateLayerTokens::HOVER);
state.pressed = true;
assert_eq!(state.state_layer_alpha(), StateLayerTokens::PRESSED);

let _fade = Md3StateLayerFade::default().with_hover_duration(0.08);
```
