# OverflowBox

`OverflowBox` lets its child lay out under constraints different from the ones the box receives, allowing the child to paint outside the box bounds. Build it with `OverflowBox::new()` and set authored bounds with `.min_width(px)`, `.max_width(px)`, `.min_height(px)`, and `.max_height(px)`; passing `f32::INFINITY` clears a bound. Unset bounds inherit the corresponding incoming parent bound rather than becoming unbounded, so a bare `OverflowBox` inside a narrow parent still wraps text at that parent width. `.alignment(Alignment)` positions the child and defaults to centered, and `.fit(OverflowBoxFit)` selects sizing policy.

`OverflowBoxFit::Max` is the default: the outer box fills the parent's content box on each auto axis. `OverflowBoxFit::DeferToChild` shrink-wraps the outer box, with its final extent clamped to `constrain(child)` by the runtime pass. The widget spawns an outer node plus an inner node that carries the child's pixel constraints with flex shrinking pinned, so children are not direct children of the `OverflowBox` root. Both nodes are marked `PassThroughNode`, allowing an `Expanded` or `Flexible` below to find the real flex parent, and overflow paints visibly rather than clipping at this box.

Because Bevy exposes no incoming constraint probe at spawn time, `sync_escape_boxes_system` prices the ancestor interval in `PostLayout` and writes inner bounds in pixels. The first frame uses spawn-time or unbounded defaults, and the priced bounds land on the following layout pass; a bound of `f32::INFINITY` clears the authored constraint. `OverflowBoxNode` exposes the live bound fields for host retuning. Use `SizedOverflowBox` when the box should report a fixed requested size while the child receives full parent constraints, and `ConstraintsTransformBox` for arbitrary transforms. No overflow warning stripes are drawn.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-overflowbox" title="OverflowBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-overflowbox)

## Try it

Click **Cycle max width** to switch the `OverflowBox` child constraint between 100 px and 230 px and watch the long child text reflow inside the fixed 150×72 box. Fit, alignment, min/height bounds, and inheritance stay fixed; the demo has no sliders, fit selector, alignment control, or bound-clearing button.

## Minimal example

```rust
OverflowBox::new()
    .fit(OverflowBoxFit::DeferToChild)
    .max_width(400.0)
    .child(UiText::new("Wide content inside a narrow parent"))
    .spawn_into(commands, Some(parent));
```
