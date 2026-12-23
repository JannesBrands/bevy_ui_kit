# State Layers & Interaction States

Every interactive Material surface shares one interaction model. Use `Md3InteractionState` and `Md3StateLayerFade` to resolve state layers consistently across widgets.

## Usage

Set the independent flags on `Md3InteractionState`: `disabled`, `hovered`, `focused`, `pressed`, `dragged`, `selected`, and `error`.

Read the result with `state_layer_alpha()`, `content_alpha()`, and `container_alpha()`.

Attach `Md3StateLayerFade` next to an `Md3RippleState` for the runtime fade. It interpolates the layer opacity over time.

## Options

### State-layer priority

`state_layer_alpha()` delegates to `StateLayerTokens::opacity_for`. It resolves at most one translucent state layer, in this order:

| State | Layer alpha |
|---|---|
| `disabled` | `0.0` |
| `dragged` | `0.16` |
| `pressed` | `0.10` |
| `hovered` | `0.08` |
| `focused` | `0.10` |
| Enabled | `0.0` |

Disabled widgets dim content to `0.38` opacity. They dim containers to `0.12`.

`StateLayerAlphas` lets plain `InkWell` surfaces substitute alphas. It uses a lower hover alpha and a higher focus alpha, with the same precedence.

### Component theme values

`Md3StateProperty<T>` stores one optional value per interaction state, plus a default. It resolves in this order:

`disabled > error > selected > pressed > dragged > hovered > focused > default`

The helpers `resolve_state_property` and `resolve_token` implement the widget-over-theme fallback chain.

## Behaviour

- When hover and focus are both active, hover wins.
- Hover and focus fade over `HOVER_STATE_FADE_SECS` (`50 ms`).
- Press fades over `PRESSED_STATE_FADE_SECS` (`200 ms`).
- `Md3StateLayerFade` supports per-state tokens or explicit tints.
- It resolves them through `Md3ResolvedStateTint`.
- Reduced Motion scales new fades to five percent duration.

## Interactive demo

<iframe src="../../demo/material/?sample=material-state-layers-interaction-states" title="State Layers & Interaction States interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-state-layers-interaction-states)

## Try it

- Toggle `hovered`, `focused`, `pressed`, `dragged`, `selected`, `disabled`, and `error`.
- Toggle flags in different combinations, alone and together.
- Use `Reset` to clear them.
- Watch which opacity the priority resolver selects.
- Compare the fade duration for hover versus press.
- Read the state-layer opacity, content and container alpha, fade target, and fade duration.
- Check the token strip for hover, focus, pressed, and dragged values.
- Check the disabled content and container values.
- Toggle reduced motion. Fades scale to five percent.
- The status pill reflects the last toggle.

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
