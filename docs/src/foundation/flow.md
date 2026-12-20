# Flow

`Flow` positions its children through a delegate, mirroring Flutter's paint-time flow layout. Construct a `FlowDelegate::new(paint_children)` closure or call `.get_size(...)` and `.constraints_for_child(...)` to customize sizing and per-child constraints. The `paint_children` closure receives a `FlowPaintingContext` exposing `size()`, `child_count()`, `get_child_size(index)`, and `paint_child(index, FlowChildPaint)`. Each `FlowChildPaint` carries a translation, clockwise `rotation_rad` about the child's top-left origin, per-axis `scale`, and local `opacity`, usually built fluently from `FlowChildPaint::new(translation)`.

Children are spawned absolutely positioned at the origin so normal flow layout never moves them. In `PostLayout`, `sync_flow_system` prices the incoming constraints, calls the delegate's size and child-constraint closures, then records each `paint_child` placement as a `UiTransform` (compensated for Bevy's center pivot) plus a local `UiOpacity`. A child the delegate never paints stays laid out at the origin but is hidden. Clipping defaults to true, a hard edge like Flutter's `Clip.hardEdge`; pass `.clip(false)` for no clipping. The delegate owns each child root's bounds, insets, transform, and local opacity while it stands in a `Flow`, so put custom transforms or opacity on a wrapper inside the child.

The default delegate sizes to the biggest allowed extent, passes incoming constraints through, and paints every child at the origin. `shouldRelayout` and repaint notifications are not modelled: closures re-run each pass with delta-gated writes and read captured state, so drive motion by mutating that captured value. Because placement is computed from this frame's layout, there is a one-pass lag after constraint or content changes. Children with indexes painted twice or out of range debug-assert. Flow coordinates are logical pixels.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-flow" title="Flow interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-flow)

## Try it

Click **Toggle flow layout** to switch the delegate between its compact stacked diagonal placement and its wider spread placement for the One, Two, and Three tiles. The demo has no orbit sliders, clipping toggle, or per-child scale/opacity controls; each child keeps its own size while the delegate paints it.

## Minimal example

```rust
let delegate = FlowDelegate::new(|ctx| {
    let center = ctx.size() / 2.0;
    let count = ctx.child_count().max(1) as f32;
    for index in 0..ctx.child_count() {
        let angle = index as f32 / count * std::f32::consts::TAU;
        let offset = Vec2::new(angle.cos(), angle.sin()) * 80.0;
        ctx.paint_child(
            index,
            FlowChildPaint::new(center + offset)
                .rotation_rad(angle)
                .opacity(0.9),
        );
    }
});

Flow::new(delegate)
    .size_px(260.0, 260.0)
    .child(UiText::new("Orbit"))
    .spawn_into(commands, Some(parent));
```
