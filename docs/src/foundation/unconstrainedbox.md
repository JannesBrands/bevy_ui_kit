# UnconstrainedBox

`UnconstrainedBox` frees its child from incoming constraints. Use it when a child must keep its natural size in a narrow parent.

By default it frees both axes. It then reports an outer extent clamped to `constrain(child)`.

Overflow paints visibly by default, like Flutter `Clip.none`.

## Usage

Build it with `UnconstrainedBox::new()`.

Add a child through `.child(...)`.

The box centers its child by default.

Change placement with `.alignment(Alignment)`.

Continuous `Alignment::Custom` is positioned fractionally. It does not snap to a discrete alignment.

## Options

| Method | Effect |
| --- | --- |
| `.alignment(Alignment)` | Changes child placement. |
| `.constrained_axis(Some(Axis::Horizontal))` | Keeps incoming width constrained, frees height. |
| `.constrained_axis(Some(Axis::Vertical))` | Keeps incoming height constrained, frees width. |
| `.constrained_axis(None)` | Frees both axes to `0..∞`. |
| `.clip(true)` | Hard-clips the child to the outer box bounds. |

With `None`, a child keeps its natural size even in a narrow parent.

It paints past the outer bounds.

`.clip(true)` maps to a hard edge only.

Bevy has no antialiased clip mode here.

## Behaviour

The widget spawns an outer shrink-wrapping node.

It also spawns an inner node that carries the transformed constraints.

The inner side has `flex_shrink: 0.0` and zero pixel minima.

So Taffy does not squeeze the child.

Children sit one level below the root, not as direct children.

Outer and inner nodes are marked `PassThroughNode`.

Flex-parent qualification still sees the real flex container above.

Incoming constraints are priced from ancestor styles in `PostLayout`.

`sync_escape_boxes_system` does this pricing.

The first frame lays the child out under spawn-time bounds.

The priced freed or retained bounds land on the next layout pass.

This leaves the standard one-pass lag.

Because the child measured size drives the outer extent, an oversized child may paint outside the box.

It may also paint outside its layout slot.

## Limitations

Flutter debug overflow warning indicator is not drawn.

Decide whether to clip explicitly.

For one-sided constraint transforms with presets or arbitrary closures, use `ConstraintsTransformBox`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-unconstrainedbox" title="UnconstrainedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-unconstrainedbox)

## Try it

- Click **Cycle constrained axis** to move through freeing both axes, constraining only horizontal, and constraining only vertical.
- Watch the natural-width `w_full` text child (about `254` px on one line) in the `190×92` frame.

With the horizontal axis constrained, it wraps into the frame.

With a free horizontal axis, it runs past the frame on one line.

The child text, frame, and clipping stay fixed.

The demo has no clipping toggle or parent-resize control.

## Minimal example

```rust
UnconstrainedBox::new()
    .constrained_axis(Some(Axis::Horizontal))
    .clip(false)
    .child(UiText::new("Keeps parent width but grows beyond the height limit").soft_wrap(true))
    .spawn_into(commands, Some(parent));
```
