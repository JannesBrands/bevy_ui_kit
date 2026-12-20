# SizedOverflowBox

`SizedOverflowBox` reports a requested size to its parent while allowing its child to overflow visually past that box. Construct it with `SizedOverflowBox::new(width, height)` or `SizedOverflowBox::from_size(Vec2)`; both take logical pixels and sanitize negative or non-finite values to zero. `.alignment(Alignment)` controls where the child sits within the box and defaults to centered. `Styled` can target the outer style, but the requested pixel extent is the canonical runtime-owned size; an explicit host extent retune after spawn wins when the host takes ownership.

At spawn the requested size is recorded in `SizedOverflowBoxNode`, and the widget creates an outer node plus an inner node. In `PostLayout`, `sync_escape_boxes_system` rewrites the outer extent to `constraints.constrain(requestedSize)`, so an 800-pixel box inside a 100-pixel parent reports 100 pixels and grows back to 800 when the parent grows. The inner node receives the full incoming parent constraint interval rather than the requested size, with flex shrink pinned. As a result, a text or flex child wraps or clamps at the parent width, can lay out beyond the requested bounds, and paints with visible overflow past the requested box. There is no clip toggle on this widget.

Unlike `OverflowBox`, which imposes authored constraints on the child, `SizedOverflowBox` keeps the parent's constraints for layout and only changes the extent the box itself reports. Use it when a fixed visual frame should not restrict the child's layout width. Because bounds are priced from ancestor styles after layout, the first frame uses spawn-time bounds and the constrained extent lands one pass later. Both outer and inner nodes carry `PassThroughNode` so flex-parent qualification walks through the wrapper pair correctly. Children must be reached through the added inner node when migrating from older direct-child hierarchies.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sizedoverflowbox" title="SizedOverflowBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sizedoverflowbox)

## Try it

Click **Cycle requested size** to switch the `SizedOverflowBox` between 150×70 and 96×48 while the 230 px child keeps its parent-driven layout and overflows the requested box. The parent frame and centered alignment stay fixed, and the demo has no sliders, size outlines, or alignment control.

## Minimal example

```rust
SizedOverflowBox::new(120.0, 64.0)
    .alignment(Alignment::CENTER)
    .child(UiText::new("Child lays out at parent constraints and overflows"))
    .spawn_into(commands, Some(parent));
```
