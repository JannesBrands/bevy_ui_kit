# LimitedBox

`LimitedBox` caps its child's width and height only when the corresponding incoming constraint is unbounded, mirroring Flutter's `LimitedBox`. Create it with `LimitedBox::new(max_width, max_height)` or adjust caps with `.max_width(px)` and `.max_height(px)`. The default is infinite on both axes, which maps to an `auto` maximum. Under a bounded parent the cap is ignored so the parent's size wins; under an unbounded axis — for example inside a scrolling ancestor — the authored cap applies. Negative or non-finite inputs are sanitized: positive infinity remains unbounded, while invalid values clamp to zero.

Bevy cannot probe incoming constraints during widget construction, so `LimitedBox` spawns its caps as maximum extents, records finite caps in a `LimitedBoxNode` marker, and lets `sync_sizing_boxes_system` resolve the bounded-versus-unbounded decision in `PostLayout`. A definite parent chain neutralizes the cap to `auto`; an indefinite or scrolling axis restores it. Because that write runs after layout, the box settles one layout pass after a resize.

Unlike `ConstrainedBox`, which always imposes normalized minimum and maximum bounds, `LimitedBox` only supplies a maximum and only on an unbounded axis; it never increases a child's minimum size. It is layout-only with no semantics.

In the demo, the `LimitedBox` sits in a horizontal `ScrollView` so its width axis is unbounded; click **Cycle max width** to alternate its maximum width between 140 px and 215 px while the 260 px child sits inside.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-limitedbox" title="LimitedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-limitedbox)

## Try it

Click **Cycle max width** to switch the `LimitedBox` maximum width between 140 px and 215 px inside the horizontal scrolling viewport and watch the box around the 260 px child change. The height cap stays 44 px, and there is no bounded/unbounded context toggle or height control in the demo.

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
