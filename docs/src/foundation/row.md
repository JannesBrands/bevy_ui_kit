# Row

`Row` is `bevy_ui_foundation`'s horizontal flex container and the direct counterpart of Flutter's `Row`. Its default layout centers children on the cross axis (`CrossAxisAlignment::Center`) and fills the available width (`MainAxisSize::Max`), while the height stays automatic so the row takes the tallest child's extent. Configure it with `.main_axis_alignment(MainAxisAlignment)` for `Start`, `End`, `Center`, `SpaceBetween`, `SpaceAround`, or `SpaceEvenly`, `.cross_axis_alignment(CrossAxisAlignment)` for `Start`, `End`, `Center`, `Stretch`, or `Baseline`, `.spacing(px)`, `.main_axis_size(MainAxisSize)`, `.text_direction(TextDirection)`, `.vertical_direction(VerticalDirection)`, and `.clip(bool)`. Any `Styled` padding, background, or size builder can be chained as well, and children are appended with `ParentElement::child` or `.children(...)`.

`MainAxisSize::Max` is runtime-owned: under a definite parent the row fills the available width, while inside an unbounded horizontal axis such as a scrolling ancestor it releases to `auto` and shrink-wraps. Use `MainAxisSize::Min` for an explicitly packed row. Children stay in spawn order for reading and accessibility, so spacing never changes their semantic order.

Nested flex containers compose naturally. Baseline alignment on a horizontal row requires `.text_baseline(TextBaseline)`: Bevy 0.20 exposes only the alphabetic baseline, so `TextBaseline::Ideographic` asserts in debug builds and falls back to alphabetic in release. Runtime flex fills settle in the next layout pass after a resize, the accepted one-pass Bevy/Taffy boundary.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-row" title="Row interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-row)

## Try it

Click **Cycle alignment** to move the three tiles (A, B, C) through main-axis start, center, end, space-between, and space-around. Spacing stays at 8 px and the cross axis stays centered; there are no controls for changing padding, `MainAxisSize`, children, clipping, or baseline alignment.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_row(mut commands: Commands) {
    Row::new()
        .spacing(12.0)
        .padding(8.0)
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .child(
            Container::new()
                .size_px(48.0, 32.0)
                .rounded(6.0)
                .bg(Color::srgb(0.26, 0.45, 0.86)),
        )
        .child(UiText::new("Primary action"))
        .child(UiText::new("Details"))
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Column](column.md)
- [Flex](flex.md)
