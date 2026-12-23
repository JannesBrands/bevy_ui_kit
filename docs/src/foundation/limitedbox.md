# LimitedBox

`LimitedBox` caps its child's width and height. It only applies a cap on an axis with no definite size. Use it inside a scrolling ancestor, or another unbounded parent, when a child may grow but must not pass a set maximum.

## Usage

Create it with `LimitedBox::new(max_width, max_height)`. You can also adjust the caps later with `.max_width(px)` and `.max_height(px)`.

Bevy cannot check incoming constraints while a widget is built. So `LimitedBox` spawns its caps as maximum extents instead. It records finite caps in a `LimitedBoxNode` marker.

The `sync_sizing_boxes_system` pass then decides, in `PostLayout`, whether each axis is bounded or unbounded. A definite parent chain turns the cap into `auto`. An indefinite or scrolling axis restores the cap.

## Options

| Method | Effect |
| --- | --- |
| `LimitedBox::new(max_width, max_height)` | Sets the maximum width and height. |
| `.max_width(px)` | Changes the maximum width. |
| `.max_height(px)` | Changes the maximum height. |

The default is infinite on both axes. This maps to an `auto` maximum.

## Behaviour

- Under a bounded parent, the cap is ignored. The parent's size wins.
- Under an unbounded axis, the cap you set applies.
- `LimitedBox` only supplies a maximum. It never raises a child's minimum size.
- `ConstrainedBox` always sets minimum and maximum bounds. `LimitedBox` does not.
- Negative or non-finite inputs are cleaned up. Positive infinity stays unbounded. Invalid values become `0`.
- It is layout-only. It adds no semantics.

## Limitations

- Because the decision is written after layout, the box settles one layout pass after a resize.
- A cap has no effect on a bounded axis.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-limitedbox" title="LimitedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-limitedbox)

## Try it

- Click **Cycle max width** to switch the maximum width between `140 px` and `215 px`. The `260 px` child sits inside a horizontal `ScrollView`, so its width axis is unbounded.
- Watch the box around the child change size.
- The height cap stays at `44 px`. The demo has no bounded/unbounded context toggle and no height control.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_limited_box(mut commands: Commands) {
    LimitedBox::new(200.0, 80.0)
        .child(
            Container::new()
                .w_px(320.0)
                .h_px(120.0)
                .rounded(8.0)
                .bg(Color::srgb(0.20, 0.52, 0.42))
                .child(UiText::new("Capped only when unbounded")),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [ConstrainedBox](constrainedbox.md)
- [SizedBox](sizedbox.md)
