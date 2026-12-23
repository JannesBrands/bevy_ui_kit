# IntrinsicHeight

`IntrinsicHeight` sizes its child to the child's natural height rather than filling or collapsing under the parent's height constraints. Use it for equal-height cards in a `Row`.

## Usage

Build it with `IntrinsicHeight::new()` and `.child(...)`. For equal-height cards, wrap the `Row` in `IntrinsicHeight` and give the `Row` `CrossAxisAlignment::Stretch`. Every child then receives the tallest child's intrinsic height.

## Options

| Method | Effect |
| --- | --- |
| `.step_width(px)` | Snap the secondary axis to multiples of a step. Unset by default. |
| `.step_height(px)` | Snap the primary axis to multiples of a step. Unset by default. |

Both steps are unset by default, matching Flutter's `IntrinsicHeight`, which has no step parameters. A zero or non-finite step disables snapping. A negative step disables snapping in release and asserts in debug builds.

## Behaviour

A child that would otherwise expand under unbounded height, such as a `Column` with `MainAxisSize::Max`, is tightened to its content height.

The tightened extent is clamped into the incoming constraints, so a tight parent height always wins. The outer root reports the laid-out child size.

`Styled` styles the outer node. An explicit outer extent on an axis overrides the runtime target there, while the child still tightens to it. Overflow defaults to visible.

Bevy and Taffy expose no intrinsic measurement hook. The widget therefore uses an unbounded inner probe and a `PostLayout` pass, `sync_intrinsic_system`, writing pixel stamps recorded on `IntrinsicNode`.

## Limitations

Expect a one-layout-pass lag after constraint or step changes, and note that this measurement costs more than a plain box. A content change that increases the natural height is only re-measured while the stepped target still admits it. Respawn the subtree or retune the marker when replacing content wholesale.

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
