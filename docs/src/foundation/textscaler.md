# TextScaler

`TextScaler` is a component for subtree text scaling, mirroring Flutter's `TextScaler`. Use it to scale text accessibly, cap that scaling, or stop it for one subtree.

## Usage

Attach a `TextScaler` to any ancestor entity. Or attach one to a single text with `UiText::text_scaler(TextScaler)`. The legacy `UiText::text_scale(factor)` inserts a linear scaler when the factor is not `1.0`.

Only the nearest scaler at or above a text node applies. Attachment uses nearest-ancestor resolution with replace semantics.

`UiText` records each root and span's unscaled base in `UiTextBaseFontSize`. `sync_ui_text_scaler_system` resolves the nearest `TextScaler` against the global factor from `MediaQueryData::text_scaler`. The nearest `MediaQueryDataComponent` wins over the resource.

Changing a scaler or base size re-sizes text live without respawning, including spans.

## Options

Prefer constructors over variant literals:

- `TextScaler::linear(f)`
- `TextScaler::clamped(min, max, inner)`
- `TextScaler::clamped_max(max)`
- `TextScaler::custom(fn)`
- `TextScaler::no_scaling()`

Variants are `Linear(factor)`, `Clamped { min, max, inner }`, `Custom(fn(f32) -> f32)`, and `NoScaling`.

Factors are sanitized. Non-finite or negative values collapse to `1.0`. `0.0` is legal and scales text to zero. Clamped bounds are sanitized too. An inverted or non-finite range collapses to `0.0..=∞`.

`resolve_factor(inherited)` computes the effective factor. `scale` and `scale_with` apply it to a font size.

## Behaviour

- `Linear` replaces the inherited factor.
- `NoScaling` resolves to `1.0`.
- `Custom` maps the inherited factor through a plain function pointer.
- `Clamped` clamps its inner scaler's resolution.

`clamped_max` passes the ambient factor through an identity function before clamping. This is the shape used by app bars and navigation labels. A `Clamped` wrapping `Linear(1.0)` resolves to the constant `1.0`, not a pass-through.

`Custom` scalers are capture-less. They operate on the factor rather than a font size. This is the deliberate simplification of Flutter's open subclass hook.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-textscaler" title="TextScaler interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-textscaler)

## Try it

1. Click `Cycle factor`. The raw factor steps through `0.75×`, `1.00×`, `1.40×`, and `2.00×`.
2. Compare the `Linear` subtree, the `Clamped 0.8–1.25` card, the `NoScaling` card, and the local `NoScaling` override inside the linear subtree.
3. Read the status line. It reports raw, linear, clamped, no-scaling, and override factors.

## Minimal example

```rust
// Scale an entire panel subtree:
commands.entity(panel).insert(TextScaler::linear(1.5));

// Or cap only one text widget's ambient scaling:
UiText::new("Title")
    .size(16.0)
    .text_scaler(TextScaler::clamped_max(1.3))
    .spawn_into(commands, Some(parent));
```
