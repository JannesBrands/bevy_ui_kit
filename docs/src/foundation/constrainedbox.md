# ConstrainedBox

`ConstrainedBox` imposes additional box constraints on its children. It mirrors Flutter's `ConstrainedBox`. Use it to limit the size of a child.

## Usage

Construct it with `ConstrainedBox::new(BoxConstraints)`. Chain children with `ParentElement::child`.

`BoxConstraints` stores `min_width`, `max_width`, `min_height`, and `max_height` in logical pixels. It uses `f32::INFINITY` for unbounded extents.

## Options

| Constructor or helper | Effect |
| --- | --- |
| `BoxConstraints::new(min_width, max_width, min_height, max_height)` | Creates constraints from the four bounds. |
| `tight(width, height)` | Creates tight constraints. |
| `tight_for(Option<f32>, Option<f32>)` | Creates tight constraints for the given optional bounds. |
| `tight_for_finite(...)` | Creates tight constraints for finite bounds. |
| `loose(width, height)` | Creates loose constraints. |
| `expand()` | Creates expanding constraints. |
| `expand_for(width, height)` | Expands for the given size. |

Normalization and algebra helpers include `with_min_width`, `copy_with`, `loosen`, `tighten`, `enforce`, and `constrain_size`.

## Behaviour

- Constraints are normalized. Minima clamp to `>= 0.0`. A maximum rises to at least its minimum.
- For example, `BoxConstraints::new` turns `min_width: 100.0, max_width: 90.0` into tight `100.0`. This matches Flutter's `normalize`.
- It debug-asserts only for negative or `NaN` values. Positive infinity is legal.
- Bevy cannot read incoming bounds at spawn. So `ConstrainedBox` inserts an inner pass-through node and a `ConstrainedBoxNode` marker.
- `sync_sizing_boxes_system` writes the enforced pixel interval onto the outer and inner nodes and child roots one layout pass later. It clamps the authored interval into the parent's bounds.
- Constraints affect layout only. Keep text and targets readable at the narrowest allowed size.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-constrainedbox" title="ConstrainedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-constrainedbox)

## Try it

- Click **Cycle constraints**. The `ConstrainedBox` switches between tight `150×48` and `240×58` bounds. Watch the `Constrained` label's box resize.
- The parent stays `300×98`. The demo has no per-bound sliders, normalization demo, or parent-resize control.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_constrained(mut commands: Commands) {
    ConstrainedBox::new(BoxConstraints::new(120.0, 240.0, 40.0, 80.0))
        .child(
            Container::new()
                .size_px(320.0, 120.0)
                .rounded(8.0)
                .bg(Color::srgb(0.34, 0.40, 0.78))
                .child(UiText::new("Bounded content")),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [SizedBox](sizedbox.md)
- [LimitedBox](limitedbox.md)
