# NestedScrollCoordinator

Without a coordinator, nested scroll views use the legacy handoff: the innermost view consumes a wheel or drag delta first, and the unconsumed remainder chains to ancestors in the same event. Each view keeps its own `ScrollPosition` and ballistics. Insert `NestedScrollCoordinator` on the outer root to opt the set into Flutter's `NestedScrollView` distribution instead. `NestedScrollCoordinator::new(outer, [inner])` names members, and `.with_header_extent_px(120.0)` caps how much outer travel counts as the collapsible header.

For deltas toward the end, the coordinator first clears inner overscroll, then collapses the outer header up to its cap, and only then scrolls the inners. For deltas toward the start, inners scroll back first and the outer expands with whatever remains. The pure planner is `distribute(delta, &coordinator, &snapshots)`, which returns per-member allocations; `NestedScrollSnapshot::from_state` supplies offset, max offset, axis, and acceptance. `sync_nested_ballistic_system` transfers residual fling velocity across the inner/outer boundary in the same frame, skipping views with a snap policy and all motion under reduced motion. Reversed members receive sign-flipped allocations.

The demo pairs a 260 px outer scroll view containing a 120 px collapsible header and a 20-row inner list with `NestedScrollCoordinator::new(outer, [inner]).with_header_extent_px(120.0)`. Wheel or drag inside the inner list first collapses the 120 px header and then scrolls the inner list; **Inner to end** jumps the inner list to its maximum offset, and **Reset both** returns both views to the top. Scroll roots keep their AccessKit semantics, and the coordinator only redistributes input between existing views. Known limitations: the coordinator is single-coordinate-axis in spirit, cross-axis inner/outer pairings are planned per component independently, and the header geometry itself is host-painted rather than a full multi-sliver viewport. Members are expected to share an axis/direction family.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-nestedscrollcoordinator" title="NestedScrollCoordinator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-nestedscrollcoordinator)

## Try it

Scroll or drag inside the inner list toward the end and watch the outer 120 px header collapse before the inner list starts moving. Reverse direction to see the inner list return toward its start before the header expands again. Press **Inner to end** to jump the inner list to the bottom, and **Reset both** to return both views to the top. Flick across the boundary to observe residual velocity handoff.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_nested(mut commands: Commands) {
    let outer = ScrollView::vertical()
        .extents(Vec2::new(360.0, 420.0), Vec2::new(360.0, 900.0))
        .child(SizedBox::from_size(360.0, 120.0))
        .spawn_into(&mut commands, None);

    let inner = ScrollView::vertical()
        .extents(Vec2::new(360.0, 300.0), Vec2::new(360.0, 1200.0))
        .child(SizedBox::from_size(360.0, 1200.0))
        .spawn_into(&mut commands, Some(outer));

    commands
        .entity(outer)
        .insert(NestedScrollCoordinator::new(outer, [inner]).with_header_extent_px(120.0));
}
```
