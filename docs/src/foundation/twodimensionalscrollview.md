# TwoDimensionalScrollView

`TwoDimensionalScrollView` composes an outer vertical `ScrollView` with a single inner horizontal `ScrollView`; there is deliberately no second viewport engine. The builder pins both axes with `.extents(viewport, content)`: the outer gets the vertical content height, the inner gets the horizontal content width, and `.offsets(Vec2)` maps `x` to the inner view and `y` to the outer. `.physics`, `.vertical_physics`, `.horizontal_physics`, `.show_scrollbar`, `.min_extent`, `.anchor`, and `.size(Val, Val)` configure the composition, while `ParentElement` children belong to the inner content block.

Wheel and drag forwarding naturally routes vertical deltas over the inner view to the outer one and horizontal deltas into the inner view. Spawn inserts `TwoDimensionalRoot` on the outer root; `sync_two_dimensional_handles_system` reconciles `TwoDimensionalHandles { vertical, horizontal }` with `vertical_handle()` and `horizontal_handle()`. Move both axes together with `jump_two_dimensional_scroll_to(&mut writer, handles, target)` or `animate_two_dimensional_scroll_to(...)`. Both roots are standard scroll views with AccessKit scroll nodes, keyboard scrolling, clamped or bouncing physics, and scrollbars.

The demo places a labeled 8 × 8 grid block (880 × 640 px, 110 × 80 px cells) inside a 760 × 220 px `TwoDimensionalScrollView` with scrollbars enabled. **Animate to far corner** animates the horizontal handle to 120 px and the vertical handle to 420 px in parallel over 0.35 s with `EaseInOut`, while **Back to origin** jumps both handles to zero. Known limitations: the content is one block sized in both axes, so the inner view's height follows the outer content; there is no diagonal cache geometry or `ChildVicinity` materialization. For huge virtualized vertical grids, prefer `VirtualGridView`; for independently virtualized sections, use `CustomScrollView`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-twodimensionalscrollview" title="TwoDimensionalScrollView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-twodimensionalscrollview)

## Try it

Scroll the grid vertically and horizontally with the wheel, a drag, or the scrollbars, and watch the cell labels change across rows and columns. Press **Animate to far corner** to move both axes together to the bottom-right corner, then press **Back to origin** to jump both axes back to zero instantly. The two scrollbars reflect the independent vertical and horizontal offsets.

## Minimal example

```rust
use bevy::ecs::message::MessageWriter;
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_table(mut commands: Commands) {
    let _root = TwoDimensionalScrollView::new()
        .extents(Vec2::new(420.0, 300.0), Vec2::new(1600.0, 1200.0))
        .offsets(Vec2::new(200.0, 80.0))
        .show_scrollbar(true)
        .size(Val::Px(420.0), Val::Px(300.0))
        .child(Container::new().w_px(1600.0).h_px(1200.0))
        .spawn_into(&mut commands, None);
}

fn jump_both(mut writer: MessageWriter<ScrollTo>, handles: &TwoDimensionalHandles) {
    jump_two_dimensional_scroll_to(&mut writer, *handles, Vec2::new(600.0, 400.0));
}
```
