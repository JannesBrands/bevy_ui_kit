# OverflowBar

`OverflowBar` lays its children out in a horizontal row and switches the whole group to a vertical column when the row no longer fits, mirroring Flutter's `OverflowBar`. Unlike `Wrap`, it does not flow children across multiple rows, and it never shrinks children to force a fit: builder children are pinned to `flex_shrink: 0`, and the runtime system re-pins imperatively attached children before measuring. Start with `OverflowBar::new()` and configure `.spacing(px)` for the horizontal gap, `.alignment(MainAxisAlignment)` for horizontal distribution (a non-`None` alignment makes the bar full width), `.overflow_spacing(px)` for the vertical fallback gap, `.overflow_alignment(OverflowBarAlignment)` for `Start`, `End`, or `Center` in the fallback column, `.overflow_direction(VerticalDirection)`, and `.text_direction(TextDirection)`.

`update_overflow_bars_system` runs in `PostLayout` and reads this frame's child widths against the reconstructed incoming maximum width, or a definite bar width when set. On overflow it switches the bar to a column spanning the available width; flipping back restores an automatic width. Because the decision is measured after layout, the bar settles in the first layout pass after a resize. The public `OverflowBarNode` component exposes live fields for hosts that retune the bar at runtime.

Buttons keep their spawn order in both layouts, so reading and focus order stay stable. In the demo, click **Toggle bar width** to switch the bar between 336 px and 220 px and watch the Save, Cancel, and More actions move from a single row into a centered column.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-overflowbar" title="OverflowBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-overflowbar)

## Try it

Click **Toggle bar width** to switch between 336 px (three actions in a row) and 220 px (Save, Cancel, and More stacked in a centered column). Spacing, overflow spacing, and `OverflowBarAlignment` stay fixed in the demo.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_actions(mut commands: Commands) {
    OverflowBar::new()
        .w_px(260.0)
        .spacing(8.0)
        .overflow_spacing(6.0)
        .overflow_alignment(OverflowBarAlignment::Center)
        .child(
            Container::new()
                .padding_xy(12.0, 8.0)
                .rounded(8.0)
                .bg(Color::srgb(0.26, 0.45, 0.86))
                .child(UiText::new("Save")),
        )
        .child(
            Container::new()
                .padding_xy(12.0, 8.0)
                .rounded(8.0)
                .bg(Color::srgb(0.35, 0.38, 0.46))
                .child(UiText::new("Cancel")),
        )
        .child(
            Container::new()
                .padding_xy(12.0, 8.0)
                .rounded(8.0)
                .bg(Color::srgb(0.35, 0.38, 0.46))
                .child(UiText::new("More")),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Wrap](wrap.md)
- [Row](row.md)
