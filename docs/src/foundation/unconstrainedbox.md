# UnconstrainedBox

`UnconstrainedBox` lays its child out free of the incoming constraints on both axes by default, then reports an outer extent clamped to `constrain(child)`. Build it with `UnconstrainedBox::new()` and add a child through `.child(...)`. The box centers its child by default; `.alignment(Alignment)` changes placement, with continuous `Alignment::Custom` snapping to the nearest discrete alignment. `.constrained_axis(Some(Axis::Horizontal))` keeps the incoming width interval constrained while freeing the height, and `Some(Axis::Vertical)` does the opposite. With `None`, both axes are freed to `0..∞`, so a child keeps its natural size even in a narrow parent and paints past the outer bounds.

Overflow paints visibly by default, like Flutter's `Clip.none` default. Call `.clip(true)` to hard-clip the child to the outer box bounds, which maps to a hard edge only because Bevy has no antialiased clip mode here. The widget spawns an outer shrink-wrapping node and an inner node that carries the transformed constraints, with `flex_shrink: 0.0` and zero pixel minima on the inner side so Taffy does not squeeze the child. Children therefore sit one level below the root, not as direct children; outer and inner nodes are marked `PassThroughNode` so flex-parent qualification still sees the real flex container above.

Incoming constraints are priced from ancestor styles in `PostLayout` by `sync_escape_boxes_system`. The first frame lays the child out under spawn-time bounds, and the priced freed or retained bounds land on the next layout pass, leaving the standard one-pass lag. Because the child's measured size drives the outer extent, an oversized child may paint outside the box and outside its layout slot. Flutter's debug overflow warning indicator is not drawn; decide whether to clip explicitly. For one-sided constraint transforms with presets or arbitrary closures, use `ConstraintsTransformBox`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-unconstrainedbox" title="UnconstrainedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-unconstrainedbox)

## Try it

Click **Cycle constrained axis** to move `UnconstrainedBox` through freeing both axes, constraining only the horizontal axis, and constraining only the vertical axis, and watch the natural-width `w_full` text child (about 254 px on one line) overflow the 190×92 frame differently in each mode: with the horizontal axis constrained it wraps into the frame, while a free horizontal axis lets it run past the frame on one line. The child text, frame, and clipping stay fixed, and the demo has no clipping toggle or parent-resize control.

## Minimal example

```rust
UnconstrainedBox::new()
    .constrained_axis(Some(Axis::Horizontal))
    .clip(false)
    .child(UiText::new("Keeps parent width but grows beyond the height limit").soft_wrap(true))
    .spawn_into(commands, Some(parent));
```
