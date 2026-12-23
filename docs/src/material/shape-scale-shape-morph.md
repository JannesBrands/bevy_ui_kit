# Shape Scale & Shape Morph

The corner-radius scale is described by `ShapeToken`. Expressive shape animation uses `MorphShapeId` and `Md3ShapeMorphState`. Use them for rounded corners and animated shape changes.

## Usage

Attach a `ThemeShape` binding to expose a token or a custom spec. The geometry sync then uses it.

Build a morph with `Md3ShapeMorphState::new(from, to)` or `resting(shape)`. Decorate it with `with_rotation` and `with_wave`.

Call `retarget` for a new target shape. Call `retarget_radii` for action-surface corners. Step the morph with `advance`.

## Options

### ShapeToken

| Token | Radius |
|---|---|
| `None` | `0 dp` |
| `ExtraSmall` | `4 dp` |
| `Small` | `8 dp` |
| `Medium` | `12 dp` |
| `Large` | `16 dp` |
| `LargeIncreased` | `20 dp` |
| `ExtraLarge` | `28 dp` |
| `ExtraLargeIncreased` | `32 dp` |
| `ExtraExtraLarge` | `48 dp` |
| `Full` | Infinity; clamp to half the shorter edge |

### ShapeSpec

`ShapeSpec` stores four independent radii in `[top_left, top_right, bottom_right, bottom_left]` order.

It has constructors for symmetrical or asymmetric corners. It also provides:

- `clamped_to`
- `optical_inner_radius`
- `inset`
- `resolve`, with RTL awareness
- `lerp`
- `scale`

### Shape morph

| Method | Effect |
|---|---|
| `Md3ShapeMorphState::new(from, to)` | Morph from `from` to `to` |
| `resting(shape)` | Rest at `shape` |
| `with_rotation` | Add rotation |
| `with_wave` | Add a wave |
| `retarget` | Move to a new target shape |
| `retarget_radii` | Move action-surface corners |
| `advance` | Step the state machine |

`advance` runs over `SHAPE_MORPH_DURATION_SECS` (`0.45 s`) for SDF shapes. It runs over `RADIUS_MORPH_DURATION_SECS` (`0.2 s`, fast-out-slow-in) for corner radii.

`MorphShapeId` names the 35 Material Expressive shapes.

## Behaviour

- `Full` resolves to infinity. Consumers clamp it to half the shorter edge.
- The GPU `Md3ShapeMorphMaterial` registers only when a renderer exists.
- Headless runs still advance state.
- Reduced Motion plays morphs at twenty times speed.

## Limitations

- The SDF shader implements thirteen shape families. Several of the 35 shape identifiers alias or approximate others.
- The SDF material is deliberately not attached to entities that already own an `Md3RippleState`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-shape-scale-shape-morph" title="Shape Scale & Shape Morph interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-shape-scale-shape-morph)

## Try it

- Compare the ten corner-radius tokens.
- Compare the four asymmetric `ShapeSpec` helpers: `corners`, `inset`, `scale`, and `clamped_to`.
- Use `Morph to next shape` to retarget to the next `MorphShapeId`.
- Use `Retarget radii` to move corner radii between `4` and `28 dp`.
- Use `Rotate +45°` to rotate by `45°` steps.
- Use `Toggle wave` to switch between off and `0.12` amplitude.
- Watch progress, source and target shapes, rotation, and wave amplitude and phase.
- Watch the four eased radii in the live readout.

## Minimal example

```rust
use bevy_ui_material::{
    Md3ShapeMorphState, MorphShapeId, ShapeSpec, ShapeToken, ThemeShape,
};

let _shape = ThemeShape::from_token(ShapeToken::Large);
let asymmetric = ShapeSpec::corners([4.0, 8.0, 12.0, 16.0]);
assert_eq!(asymmetric.radii(), [4.0, 8.0, 12.0, 16.0]);

let mut morph = Md3ShapeMorphState::new(MorphShapeId::Circle, MorphShapeId::Cookie9Sided)
    .with_rotation(0.25)
    .with_wave(0.12, 0.0);
morph.advance(0.2);
```
