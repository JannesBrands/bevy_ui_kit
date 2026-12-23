# TwoDimensionalScrollView

`TwoDimensionalScrollView` scrolls content on both axes. Use it when a grid or table needs vertical and horizontal scrolling together.

It composes one outer vertical `ScrollView` with one inner horizontal `ScrollView`. There is deliberately no second viewport engine.

## Usage

Pin both axes with `.extents(viewport, content)`.

- The outer view gets the vertical content height.
- The inner view gets the horizontal content width.

Set the start position with `.offsets(Vec2)`. `x` maps to the inner view. `y` maps to the outer view.

`ParentElement` children belong to the inner content block.

Spawn inserts `TwoDimensionalRoot` on the outer root.

`sync_two_dimensional_handles_system` reconciles `TwoDimensionalHandles { vertical, horizontal }`.

Read the handles with `vertical_handle()` and `horizontal_handle()`.

Move both axes together:

- `jump_two_dimensional_scroll_to(&mut writer, handles, target)`
- `animate_two_dimensional_scroll_to(...)`

## Options

| Method | Effect |
| --- | --- |
| `.physics` | Configures the composition. |
| `.vertical_physics` | Configures the composition. |
| `.horizontal_physics` | Configures the composition. |
| `.show_scrollbar` | Configures the composition. |
| `.min_extent` | Configures the composition. |
| `.anchor` | Configures the composition. |
| `.size(Val, Val)` | Configures the composition. |

## Behaviour

Wheel and drag forwarding routes vertical deltas over the inner view to the outer view.

Horizontal deltas go into the inner view.

Both roots are standard scroll views.

- Clamped or bouncing physics applies.
- Scrollbars are available.

### Accessibility

Both roots have AccessKit scroll nodes.

Keyboard scrolling works on both axes.

### Demo contents

The demo shows a labeled `8 × 8` grid block.

- Block size: `880 × 640` px.
- Cell size: `110 × 80` px.
- Viewport: `760 × 220` px.
- Scrollbars: enabled.

**Animate to far corner** animates the horizontal handle to `120` px and the vertical handle to `420` px in parallel.

It takes `0.35` s with `EaseInOut`.

**Back to origin** jumps both handles to zero.

## Limitations

The content is one block sized in both axes.

The inner view height follows the outer content.

There is no diagonal cache geometry.

There is no `ChildVicinity` materialization.

For huge virtualized vertical grids, prefer `VirtualGridView`.

For independently virtualized sections, use `CustomScrollView`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-twodimensionalscrollview" title="TwoDimensionalScrollView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-twodimensionalscrollview)

## Try it

- Scroll vertically and horizontally with the wheel, a drag, or the scrollbars.
- Watch the cell labels change across rows and columns.
- Press **Animate to far corner** to move both axes to the bottom-right corner.
- Press **Back to origin** to jump both axes back to zero instantly.

The two scrollbars show the independent vertical and horizontal offsets.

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
