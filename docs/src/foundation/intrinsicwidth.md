# IntrinsicWidth

`IntrinsicWidth` sizes its child to the child's natural, unconstrained width instead of letting the parent stretch or shrink it. Use it to give siblings equal width without hard-coded pixels.

## Usage

Build it with `IntrinsicWidth::new()`, then add a child through `ParentElement::child`. The builder also implements `Styled`, so padding, background, border, and alignment apply to the outer root.

A common pattern is wrapping each button or label in `IntrinsicWidth` with the same step. Siblings then become equal-width without hard-coded pixels.

## Options

| Method | Effect |
| --- | --- |
| `.step_width(px)` | Snap the tightened width up to a multiple of a logical-pixel step. Unset by default. |
| `.step_height(px)` | Snap and tighten the secondary axis as well. Unset by default. |

Both steps default to unset, matching Flutter's unsnapped behavior. Step values that are zero, negative, or non-finite disable snapping, while negative values debug-assert.

## Behaviour

The child is measured in an unbounded inner probe and then given tight width constraints (`min == max`) equal to the stepped intrinsic width, clamped into the incoming constraints. A tight parent width still wins.

The box reports the laid-out child size, and an explicit outer extent set through `Styled` also wins over the runtime target. The root defaults to visible overflow.

Bevy and Taffy have no synchronous intrinsic-measurement protocol, so this is implemented as a `PostLayout` specialization. `sync_intrinsic_system` writes tight pixel stamps and records them on `IntrinsicNode`. Changing step values on `IntrinsicNode` re-prices on the next pass.

## Limitations

Expect a one-layout-pass lag after a constraint or step change, and a higher cost than a plain `SizedBox` because the subtree is measured through a probe. A content change that raises the natural width is only re-measured while the stepped target still admits it. For wholesale content replacement, respawn the subtree or retune the marker.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-intrinsicwidth" title="IntrinsicWidth interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-intrinsicwidth)

## Try it

Click **Cycle step width** to toggle the snap step between 16 px and 48 px around the 120 px child tile and watch the outer box width snap to the stepped value. Padding stays 4 px, and there are no label or step-off controls in the demo.

## Minimal example

```rust
IntrinsicWidth::new()
    .step_width(16.0)
    .padding(8.0)
    .child(UiText::new("Save changes"))
    .spawn_into(commands, Some(parent));
```
