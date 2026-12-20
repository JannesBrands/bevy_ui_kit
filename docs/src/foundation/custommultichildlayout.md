# CustomMultiChildLayout

`CustomMultiChildLayout` sizes and positions multiple children with a delegate. Create `CustomMultiChildLayoutDelegate::new(perform_layout)` and optionally replace the sizing closure with `.get_size(|constraints| ...)`; `.perform_layout(...)` can also replace the placement closure. The delegate's `perform_layout` receives a `MultiChildLayoutContext` with `size()`, `child_count()`, `has_child(index)`, `get_child_size(index)`, `layout_child(index, BoxConstraints)`, and `position_child(index, offset)`. Each `layout_child` call records the constraints stamped on that child and returns its measured size constrained into the interval; `position_child` records the origin offset. Build the widget with `CustomMultiChildLayout::new(delegate)` or `new_default()`, then add children.

Bevy has no `LayoutId` parent-data widget, so child identity is the index in `Children` order: index `0` is the first child passed to `.child(...)`. Reordering children reassigns ids, so respawn when ids need to keep their meaning. Children spawn absolutely positioned at the origin and stay the same entities across resizes and delegate retunes; only their `Node` bounds and insets are restamped, preserving state, focus, and scroll. `layout_child` must be called exactly once per child per pass: forgetting a child debug-asserts and falls back to loose container constraints at the origin, while calling twice debug-asserts and keeps the first result. Repeated `position_child` calls keep the last offset, and unpositioned children remain at the origin.

`sync_custom_multi_child_layout_system` runs in `PostLayout` and owns the root's runtime pixel size plus each child's bounds and insets. A tight request reports its tight size immediately, while a loose measurement settles one pass after a content change, matching the general one-pass runtime lag. `shouldRelayout` and relayout notifications are not modelled; closures re-run every pass with delta-gated writes and read captured state. The default delegate takes the biggest allowed size and lays every child out loose at the origin.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-custommultichildlayout" title="CustomMultiChildLayout interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-custommultichildlayout)

## Try it

Click **Toggle delegate layout** to flip the delegate from a vertical stack of the One, Two, and Three tiles to a centered horizontal row. The 316×112 container size and child content stay fixed, and there are no size, content, or preset controls in the demo.

## Minimal example

```rust
let delegate = CustomMultiChildLayoutDelegate::new(|ctx| {
    let size = ctx.size();
    let header = ctx.layout_child(0, BoxConstraints::loose(size.x, 32.0));
    ctx.position_child(0, Vec2::ZERO);
    let body_height = (size.y - header.y).max(0.0);
    ctx.layout_child(1, BoxConstraints::loose(size.x, body_height));
    ctx.position_child(1, Vec2::new(0.0, header.y));
});

CustomMultiChildLayout::new(delegate)
    .size_px(300.0, 180.0)
    .child(UiText::new("Header"))
    .child(UiText::new("Body"))
    .spawn_into(commands, Some(parent));
```
