# CustomMultiChildLayout

`CustomMultiChildLayout` sizes and positions multiple children. It uses a delegate to do the layout.

## Usage

Create `CustomMultiChildLayoutDelegate::new(perform_layout)`. Optionally replace the sizing closure with `.get_size(|constraints| ...)`. Build the widget with `CustomMultiChildLayout::new(delegate)` or `new_default()`. Then add children.

The delegate's `perform_layout` receives a `MultiChildLayoutContext`. It provides these methods:

- `size()`
- `child_count()`
- `has_child(index)`
- `get_child_size(index)`
- `layout_child(index, BoxConstraints)`
- `position_child(index, offset)`

Each `layout_child` call records the constraints stamped on that child. It returns the measured size constrained into the interval. `position_child` records the origin offset.

## Options

| Method | Effect |
| --- | --- |
| `.get_size(...)` | Replaces the sizing closure. |
| `.perform_layout(...)` | Replaces the placement closure. |

## Behaviour

- Child identity is the index in `Children` order. Bevy has no `LayoutId` parent-data widget. Index `0` is the first child passed to `.child(...)`.
- Children spawn absolutely positioned at the origin. They stay the same entities across resizes and delegate retunes. Only their `Node` bounds and insets are restamped. This preserves state, focus, and scroll.
- Call `layout_child` exactly once per child per pass. If you forget a child, it debug-asserts and falls back to loose container constraints at the origin. If you call it twice, it debug-asserts and keeps the first result.
- Repeated `position_child` calls keep the last offset. Unpositioned children remain at the origin.
- `sync_custom_multi_child_layout_system` runs in `PostLayout`. It owns the root's runtime pixel size plus each child's bounds and insets.
- A tight request reports its tight size immediately. A loose measurement settles one pass after a content change. This matches the general one-pass runtime lag.
- The default delegate takes the biggest allowed size. It lays every child out loose at the origin.

## Limitations

- Reordering children reassigns ids. Respawn when ids need to keep their meaning.
- `shouldRelayout` is modelled through `.should_relayout(...)`. `request_relayout` asks for a new pass. A settled layout with unchanged inputs skips the delegate closures.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-custommultichildlayout" title="CustomMultiChildLayout interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-custommultichildlayout)

## Try it

- Click **Toggle delegate layout**. The delegate flips from a vertical stack of the `One`, `Two`, and `Three` tiles to a centered horizontal row.
- The `316×112` container size and child content stay fixed. There are no size, content, or preset controls in the demo.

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
