# Flow

`Flow` positions its children through a delegate. It mirrors Flutter's paint-time flow layout. Use it for custom placement of each child.

## Usage

Construct a `FlowDelegate::new(paint_children)` closure. Call `.get_size(...)` to customize sizing. Call `.constraints_for_child(...)` to customize per-child constraints.

The `paint_children` closure receives a `FlowPaintingContext`. It exposes `size()`, `child_count()`, `get_child_size(index)`, and `paint_child(index, FlowChildPaint)`.

Children are spawned absolutely positioned at the origin. Normal flow layout never moves them.

## Options

Each `FlowChildPaint` carries these values. Build it fluently from `FlowChildPaint::new(translation)`.

| Value | Effect |
| --- | --- |
| `translation` | Sets where the child is painted. |
| `rotation_rad` | Rotates clockwise about the child's top-left origin. |
| `scale` | Sets per-axis scale. |
| `opacity` | Sets local opacity. |
| `.clip(false)` on `Flow` | Turns off clipping. Clipping defaults to `true`. |

Clipping uses a hard edge, like Flutter's `Clip.hardEdge`.

## Behaviour

In `PostLayout`, `sync_flow_system` prices the incoming constraints. It calls the delegate's size and child-constraint closures. It records each `paint_child` placement as a `UiTransform`, compensated for Bevy's centre pivot. It also records a local `UiOpacity`.

A child the delegate never paints stays laid out at the origin. It is hidden.
The delegate owns each child root's bounds, insets, transform, and local opacity while it is in a `Flow`. Put custom transforms or opacity on a wrapper inside the child.
- The default delegate sizes to the biggest allowed extent. It passes incoming constraints through. It paints every child at the origin.
- Closures re-run when inputs change, or when a relayout or repaint is requested. A settled flow with unchanged inputs skips them. They read captured state. Drive motion by mutating that captured value.
- Flow coordinates are logical pixels.

## Limitations

- `shouldRelayout` and `shouldRepaint` are modelled through `.should_relayout(...)` and `.should_repaint(...)`. `request_relayout` and `request_repaint` ask for a new pass.
- Placement uses this frame's layout. There is a one-pass lag after constraint or content changes.
- Painting a child index twice debug-asserts. Painting an out-of-range index debug-asserts.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-flow" title="Flow interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-flow)

## Try it

1. Click **Toggle flow layout**. The delegate switches between compact stacked diagonal placement and wider spread placement for the One, Two, and Three tiles.
2. Watch each tile. Each child keeps its own size while the delegate paints it.

The demo has no orbit sliders. It has no clipping toggle. It has no per-child scale or opacity controls.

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
