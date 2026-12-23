# NestedScrollCoordinator

Nested scroll views need a rule for who consumes a scroll delta first. Without a coordinator, they use a legacy handoff. Use `NestedScrollCoordinator` for Flutter's `NestedScrollView` distribution instead.

## Usage

Insert `NestedScrollCoordinator` on the outer root. Build the existing scroll views first, then name them as members.

Name the members with `NestedScrollCoordinator::new(outer, [inner])`.

## Options

| Method | Effect |
| --- | --- |
| `NestedScrollCoordinator::new(outer, [inner])` | Names the outer view and its inner views. |
| `.with_header_extent_px(120.0)` | Caps how much outer travel counts as the collapsible header. |

## Behaviour

Without a coordinator, the handoff is simpler:

- The innermost view consumes a wheel or drag delta first.
- The unconsumed remainder chains to ancestors in the same event.
- Each view keeps its own `ScrollPosition` and ballistics.

With a coordinator, direction decides the order.

**Toward the end:** the coordinator first clears inner overscroll. It then collapses the outer header, up to its cap. Only then does it scroll the inners.

**Toward the start:** the inners scroll back first. The outer expands with whatever remains.

Other details:

- The pure planner is `distribute(delta, &coordinator, &snapshots)`. It returns per-member allocations.
- `NestedScrollSnapshot::from_state` supplies offset, max offset, axis, and acceptance.
- `sync_nested_ballistic_system` transfers residual fling velocity across the inner/outer boundary in the same frame.
- It skips views with a snap policy. It also skips all motion under reduced motion.
- Reversed members receive sign-flipped allocations.
- The coordinator only redistributes input between existing views.

## Accessibility

Scroll roots keep their AccessKit semantics. The coordinator does not replace them.

## Limitations

- The coordinator is single-coordinate-axis in spirit. Cross-axis inner/outer pairings are planned per component independently.
- Members are expected to share an axis and direction family.
- Header geometry is host-painted. It is not a full multi-sliver viewport.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-nestedscrollcoordinator" title="NestedScrollCoordinator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-nestedscrollcoordinator)

## Try it

- The demo pairs a `260 px` outer scroll view, with a `120 px` collapsible header, and a 20-row inner list.
- Scroll or drag inside the inner list toward the end. Watch the outer `120 px` header collapse before the inner list starts moving.
- Reverse direction. The inner list returns toward its start before the header expands again.
- Press **Inner to end** to jump the inner list to the bottom.
- Press **Reset both** to return both views to the top.
- Flick across the boundary to observe the residual velocity handoff.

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
