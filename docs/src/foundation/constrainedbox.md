# ConstrainedBox

`ConstrainedBox` imposes additional box constraints on its children and mirrors Flutter's `ConstrainedBox`. Construct it with `ConstrainedBox::new(BoxConstraints)` and chain children with `ParentElement::child`. `BoxConstraints` stores `min_width`, `max_width`, `min_height`, and `max_height` in logical pixels, using `f32::INFINITY` for unbounded extents. Constructors include `BoxConstraints::new(min_width, max_width, min_height, max_height)`, `tight(width, height)`, `tight_for(Option<f32>, Option<f32>)`, `tight_for_finite(...)`, `loose(width, height)`, `expand()`, and `expand_for(width, height)`, with normalization and algebra helpers such as `with_min_width`, `copy_with`, `loosen`, `tighten`, `enforce`, and `constrain_size`.

Constraints are normalized so minima clamp to `>= 0.0` and a maximum rises to at least its minimum: `BoxConstraints::new` turns `min_width: 100.0, max_width: 90.0` into tight `100.0`, matching Flutter's `normalize`, and debug-asserts only for negative or `NaN` values (positive infinity is legal). Because Bevy cannot read incoming bounds at spawn, `ConstrainedBox` inserts an inner pass-through node and a `ConstrainedBoxNode` marker; `sync_sizing_boxes_system` writes the enforced pixel interval onto outer and inner nodes and child roots one layout pass later, clamping the authored interval into the parent's bounds.

Constraints affect layout only; keep text and targets readable at the narrowest allowed size. In the demo, click **Cycle constraints** to switch the tight constraints between 150×48 and 240×58.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-constrainedbox" title="ConstrainedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-constrainedbox)

## Try it

Click **Cycle constraints** to switch the `ConstrainedBox` between tight `150×48` and `240×58` bounds and watch the Constrained label's box resize. The parent stays 300×98, and the demo has no per-bound sliders, normalization demo, or parent-resize control.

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
