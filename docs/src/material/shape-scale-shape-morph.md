# Shape Scale & Shape Morph

The corner-radius scale is described by `ShapeToken`, whose ten steps run from `None` (`0 dp`) through `ExtraSmall` (`4 dp`), `Small` (`8 dp`), `Medium` (`12 dp`), `Large` (`16 dp`), `LargeIncreased` (`20 dp`), `ExtraLarge` (`28 dp`), `ExtraLargeIncreased` (`32 dp`), and `ExtraExtraLarge` (`48 dp`) to `Full`, which resolves to infinity so consumers clamp it to half the shorter edge. `ShapeSpec` stores four independent radii in `[top_left, top_right, bottom_right, bottom_left]` order, with constructors for symmetrical or asymmetric corners, `clamped_to`, `optical_inner_radius`, `inset`, RTL-aware `resolve`, `lerp`, and `scale`. Attach a `ThemeShape` binding to expose either a token or a custom spec to the geometry sync.

Expressive shape animation is driven by `MorphShapeId`, which names the 35 Material Expressive shapes, and `Md3ShapeMorphState`. Build a morph with `Md3ShapeMorphState::new(from, to)` or `resting(shape)`, decorate it with `with_rotation` and `with_wave`, then call `retarget` for a new target shape or `retarget_radii` for action-surface corners. `advance` steps the state machine over `SHAPE_MORPH_DURATION_SECS` (`0.45 s`) for SDF shapes and `RADIUS_MORPH_DURATION_SECS` (`0.2 s`, fast-out-slow-in) for corner radii. The GPU `Md3ShapeMorphMaterial` is registered only when a renderer exists; headless runs still advance state, and Reduced Motion plays morphs at twenty times speed.

The demo previews all ten `ShapeToken` radii, four asymmetric `ShapeSpec` helpers (`corners`, `inset`, `scale`, and `clamped_to`), and an animated morph preview with a live readout of progress, source and target shapes, rotation, wave amplitude and phase, and the four eased radii. Controls retarget the morph to the next `MorphShapeId`, retarget corner radii between `4` and `28 dp`, rotate by `45°` steps, and toggle the wave track between off and `0.12` amplitude. The SDF shader implements thirteen shape families, so several of the 35 shape identifiers alias or approximate others, and the SDF material is deliberately not attached to entities that already own an `Md3RippleState`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-shape-scale-shape-morph" title="Shape Scale & Shape Morph interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-shape-scale-shape-morph)

## Try it

Compare the ten corner-radius tokens and four asymmetric `ShapeSpec` helpers, then use `Morph to next shape`, `Retarget radii`, `Rotate +45°`, and `Toggle wave` to drive the morph preview. Watch the live readout for progress, rotation, wave values, and eased corner radii.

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
