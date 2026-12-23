# VirtualListView

`VirtualListView` virtualizes a long list with fixed-size items. Use it for many rows or columns of one size, where only the window near the viewport should exist as entities.

## Usage

Use `VirtualListView::new(total_count, item_extent_px, viewport_extent_px, build_item)` for vertical rows. Use `VirtualListView::horizontal(...)` for horizontal columns.

The build closure receives `(index, &mut Commands, parent)` and returns the row entity. Chain options and style, then spawn the list with `spawn_into(...)`.

## Options

| Method | Effect |
| --- | --- |
| `.cache_extent_px(px)` | Set the pixel cache beyond each viewport edge. Default is `0.8 × viewport`, or `250 px` when the viewport is `0`. |
| `.overscan(items)` | Set extra items past each edge. An explicit value wins over the pixel cache. |
| `.keep_alive_max(max)` | Retain up to `max` out-of-range rows hidden, preserving entity state. Default `0` despawns at once. |
| `.physics(...)` | Set the scroll physics. |
| `.deceleration_rate(...)` | Set the deceleration rate. |
| `.scroll_config(...)` | Set the per-view `ScrollConfig`. |
| `.always_scrollable(...)` | Accept scrolling even when the content fits the viewport. |
| `.scroll_offset(...)` | Set the initial scroll offset. |
| `.clip_behavior(...)` | Set the viewport clipping behaviour. |
| `.page_snap(...)` | Enable page snapping with a page extent. |
| `.fixed_extent_snap(...)` | Enable fixed-extent snapping with a `FixedExtentSnap`. |
| `.index_offset(...)` | Set the logical index of content position `0`. |
| `.looping(...)` | Wrap the index passed to the builder modulo `total_count`. |

The list also accepts the same scrollbar builders as `ScrollView`.

## Behaviour

- Rows are absolutely positioned at `index * item_extent_px`, where `index` is the content position.
- A spacer sized to `total_count * item_extent_px` holds the full list extent.
- Only rows intersecting the viewport, plus the cache overscan, are materialized.
- Rows retained by `.keep_alive_max(max)` are hidden and stay out of layout.

The demo describes `1,000` logical rows of `32 px` each in a `760 × 220 px` viewport. It shows a scrollbar with `.thumb_visibility(true)`.

## Accessibility

The root is a real scroll root. It carries `ScrollViewState` and `ScrollPosition`, and deliberately has no stock `ScrollArea`. It exposes AccessKit scroll semantics.

## Limitations

- The item extent is uniform.
- The count can change later through `VirtualListState::set_total_count(...)`.
- Variable heights require slivers or a measured list.
- Two-axis virtualization is the role of `VirtualGridView`.
- `looping` changes the representative index passed to the builder. It does not shorten the finite spacer.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-virtuallistview" title="VirtualListView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-virtuallistview)

## Try it

1. Scroll or drag through the list. Note that only the window around the viewport is materialized. Row labels such as "Virtual item 0001" confirm the position.
2. Click **Top** to jump to zero. Click **Jump to end** to jump to the bottom.
3. Click **Animate to item 500** to animate to `16,000 px` over `0.4 s` with `EaseInOut`.
4. Watch the always-visible scrollbar thumb track your position.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_long_list(mut commands: Commands) {
    VirtualListView::new(10_000, 30.0, 240.0, |index, commands, parent| {
        let row = Container::new()
            .w_full()
            .h_px(30.0)
            .padding_xy(8.0, 4.0)
            .spawn_into(commands, Some(parent));
        UiText::new(format!("Row {}", index + 1))
            .spawn_into(commands, Some(row));
        row
    })
    .w_full()
    .h_px(240.0)
    .overscan(4)
    .physics(ScrollPhysics::Bouncing)
    .show_scrollbar(true)
    .spawn_into(&mut commands, None);
}
```
