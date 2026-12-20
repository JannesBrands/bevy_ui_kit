# Flex

`Flex` is the direction-agnostic flex container behind `Row` and `Column`. Construct it with `Flex::new(FlexDirection)`, `Flex::row()`, or `Flex::column()`; `Default` builds a row. It offers the shared flex builders `.main_axis_alignment(MainAxisAlignment)`, `.cross_axis_alignment(CrossAxisAlignment)`, `.spacing(px)`, `.main_axis_size(MainAxisSize)`, `.text_direction(TextDirection)`, `.vertical_direction(VerticalDirection)`, `.text_baseline(TextBaseline)`, and `.clip(bool)`, plus the full `Styled` surface and `ParentElement` children. Prefer `Row` or `Column` when the axis is fixed, and reach for `Flex` when the direction is chosen dynamically.

`FlexFit` controls how a flexible child occupies its share of the main axis: `FlexFit::Loose` is the default and lets the child stay smaller than the available space, while `FlexFit::Tight` makes it fill the share, as `Expanded` does. `TextDirection::Rtl` sets right-to-left resolution and `VerticalDirection::Up` reverses a vertical main axis or flips a horizontal cross axis. Baseline alignment is horizontal-only and requires `.text_baseline(TextBaseline)`; Bevy 0.20 aligns on the alphabetic baseline only, so `TextBaseline::Ideographic` asserts in debug builds and falls back in release.

`MainAxisSize::Max` fills a bounded main axis and releases to shrink-wrap inside an unbounded axis such as a scroll view. Runtime fills settle one layout pass after a resize, the accepted Bevy/Taffy boundary.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-flex" title="Flex interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-flex)

## Try it

Click **Toggle direction** to switch the `Flex` container between row and column layouts and watch the three tiles (One, Two, Three) reflow. The 8 px gap swaps between the column and row axes, while alignment and child fits stay fixed; the demo does not expose `Flexible` fit controls.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_flex(mut commands: Commands) {
    Flex::row()
        .spacing(8.0)
        .main_axis_alignment(MainAxisAlignment::Start)
        .child(UiText::new("Flex"))
        .child(
            Flexible::with_fit(1.0, FlexFit::Tight).child(
                Container::new()
                    .h_px(36.0)
                    .rounded(8.0)
                    .bg(Color::srgb(0.34, 0.40, 0.78)),
            ),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Row](row.md)
- [Expanded](expanded.md)
