# SizedOverflowBox

`SizedOverflowBox` reports a requested size to its parent. It still lets the child lay out and paint past that box. Use it when a fixed visual frame must not restrict the child's layout width.

## Usage

Construct the box with `SizedOverflowBox::new(width, height)` or `SizedOverflowBox::from_size(Vec2)`. Both take logical pixels. Negative or non-finite values sanitize to zero. Add the child, then spawn the box into its parent.

## Options

| Method | Effect |
| --- | --- |
| `.alignment(Alignment)` | Controls where the child sits within the box. Defaults to centered. |
| `Styled` | Can target the outer style. The requested pixel extent stays the canonical runtime-owned size. |

An explicit host extent retune after spawn wins when the host takes ownership of the extent.

## Behaviour

At spawn, the requested size is recorded in `SizedOverflowBoxNode`. The widget creates an outer node plus an inner node. Both nodes carry `PassThroughNode`, so flex-parent qualification walks through the wrapper pair correctly.

In `PostLayout`, `sync_escape_boxes_system` rewrites the outer extent to `constraints.constrain(requestedSize)`. An `800`-pixel box inside a `100`-pixel parent reports `100` pixels. It grows back to `800` when the parent grows.

The inner node receives the full incoming parent constraint interval, not the requested size. Flex shrink is pinned. So a text or flex child wraps or clamps at the parent width. It can lay out beyond the requested bounds and paints with visible overflow past the box.

Unlike `OverflowBox`, which imposes authored constraints on the child, this widget keeps the parent's constraints for layout. It only changes the extent the box itself reports. Children must be reached through the inner node when you migrate from older direct-child hierarchies.

The demo switches the requested size between `150×70` and `96×48`. The `230 px` child keeps its parent-driven layout and overflows the requested box. The parent frame and centered alignment stay fixed.

## Limitations

- There is no clip toggle on this widget.
- Bounds are priced from ancestor styles after layout. The first frame uses spawn-time bounds. The constrained extent lands one pass later.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-sizedoverflowbox" title="SizedOverflowBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-sizedoverflowbox)

## Try it

- Click **Cycle requested size** to switch between `150×70` and `96×48`. Watch the `230 px` child overflow the requested box.
- Note what the demo leaves out: it has no sliders, no size outlines, and no alignment control.

## Minimal example

```rust
SizedOverflowBox::new(120.0, 64.0)
    .alignment(Alignment::CENTER)
    .child(UiText::new("Child lays out at parent constraints and overflows"))
    .spawn_into(commands, Some(parent));
```
