# IntrinsicHeight

`IntrinsicHeight` sizes its child to the child's natural height rather than filling or collapsing under the parent's height constraints. The typical use is equal-height cards in a `Row`: wrap the row in `IntrinsicHeight`, give the `Row` `CrossAxisAlignment::Stretch`, and every child receives the tallest child's intrinsic height. Build it with `IntrinsicHeight::new()` and `.child(...)`; `.step_width(px)` and `.step_height(px)` optionally snap the secondary and primary axes to multiples of a step. Both steps are unset by default, matching Flutter's `IntrinsicHeight`, which has no step parameters.

A child that would otherwise expand under unbounded height, such as a `Column` with `MainAxisSize::Max`, is tightened to its content height. The tightened extent is clamped into the incoming constraints, so a tight parent height always wins, and the outer root reports the laid-out child size. `Styled` styles the outer node; an explicit outer extent on an axis overrides the runtime target there while the child still tightens to it.

Because Bevy and Taffy expose no intrinsic measurement hook, the widget uses an unbounded inner probe and a `PostLayout` pass, `sync_intrinsic_system`, writing pixel stamps recorded on `IntrinsicNode`. Expect a one-layout-pass lag after constraint or step changes, and note that this measurement costs more than a plain box. A content change that increases the natural height is only re-measured while the stepped target still admits it; respawn the subtree or retune the marker when replacing content wholesale. Negative or non-finite steps disable snapping. Overflow defaults to visible.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-intrinsicheight" title="IntrinsicHeight interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-intrinsicheight)

## Try it

Click **Cycle step height** to toggle the snap step between 16 px and 48 px around the three-child row (tiles labelled 40, 70, and 54) and watch the outer box height snap to the tallest child's stepped extent. Padding stays 4 px, and there are no text, stretch, or non-intrinsic comparison controls.

## Minimal example

```rust
IntrinsicHeight::new()
    .child(
        Row::new()
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .spacing(8.0)
            .child(Container::new().padding(8.0).child(UiText::new("Short")))
            .child(Container::new().padding(8.0).child(UiText::new("A taller card"))),
    )
    .spawn_into(commands, Some(parent));
```
