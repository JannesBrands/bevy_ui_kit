# OverflowBar

`OverflowBar` lays children out in a horizontal row. When the row no longer fits, it switches the whole group to a vertical column. Use it for actions that should stack instead of shrink.

## Usage

Start with `OverflowBar::new()`. Add children as usual, then configure the methods below.

## Options

| Method | Effect |
| --- | --- |
| `.spacing(px)` | Sets the horizontal gap. |
| `.alignment(MainAxisAlignment)` | Sets horizontal distribution. A non-`None` value makes the bar full width. |
| `.overflow_spacing(px)` | Sets the vertical gap in the fallback column. |
| `.overflow_alignment(OverflowBarAlignment)` | Sets `Start`, `End`, or `Center` in the fallback column. |
| `.overflow_direction(VerticalDirection)` | Sets the overflow direction. |
| `.text_direction(TextDirection)` | Sets the text direction. |

## Behaviour

- Unlike `Wrap`, it does not flow children across multiple rows.
- It never shrinks children to force a fit. Builder children are pinned to `flex_shrink: 0`.
- The runtime system re-pins imperatively attached children before measuring.
- `update_overflow_bars_system` runs in `PostLayout`. It reads this frame's child widths against the reconstructed incoming maximum width, or a definite bar width when set.
- On overflow, the bar becomes a column spanning the available width. Flipping back restores an automatic width.
- Buttons keep their spawn order in both layouts. Reading and focus order stay stable.
- The public `OverflowBarNode` component exposes live fields. Hosts can retune the bar at runtime through them.

## Limitations

- The decision is measured after layout. The bar settles in the first layout pass after a resize.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-overflowbar" title="OverflowBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-overflowbar)

## Try it

- Click **Toggle bar width** to switch between `336 px` and `220 px`.
- At `336 px`, three actions sit in a row. At `220 px`, Save, Cancel, and More stack in a centered column.
- Spacing, overflow spacing, and `OverflowBarAlignment` stay fixed in the demo.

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
