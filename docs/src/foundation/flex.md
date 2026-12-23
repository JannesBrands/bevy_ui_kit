# Flex

`Flex` is the direction-agnostic flex container behind `Row` and `Column`. Use `Flex` when the direction is chosen at run time. Use `Row` or `Column` when the axis is fixed.

## Usage

Construct it with `Flex::new(FlexDirection)`, `Flex::row()`, or `Flex::column()`. `Default` builds a row. It also offers the full `Styled` surface and `ParentElement` children.

## Options

| Method | Effect |
| --- | --- |
| `.main_axis_alignment(MainAxisAlignment)` | Sets main-axis alignment. |
| `.cross_axis_alignment(CrossAxisAlignment)` | Sets cross-axis alignment. |
| `.spacing(px)` | Sets the gap between children. |
| `.main_axis_size(MainAxisSize)` | Sets the main-axis size. |
| `.text_direction(TextDirection)` | Sets text direction. |
| `.vertical_direction(VerticalDirection)` | Sets vertical direction. |
| `.text_baseline(TextBaseline)` | Sets the text baseline. |
| `.clip(bool)` | Sets clipping. |

`FlexFit` controls how a flexible child occupies its share of the main axis. `FlexFit::Loose` is the default. The child may stay smaller than the available space. `FlexFit::Tight` makes it fill the share, as `Expanded` does.

## Behaviour

`TextDirection::Rtl` sets right-to-left resolution. `VerticalDirection::Up` reverses a vertical main axis. Or, it flips a horizontal cross axis. Baseline alignment is horizontal-only. It requires `.text_baseline(TextBaseline)`.

Bevy `0.20` aligns on the alphabetic baseline only. `TextBaseline::Ideographic` asserts in debug builds. It falls back in release.
`MainAxisSize::Max` fills a bounded main axis. Inside an unbounded axis, such as a scroll view, it releases to shrink-wrap.
- Runtime fills settle one layout pass after a resize. This is the accepted Bevy/Taffy boundary.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-flex" title="Flex interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-flex)

## Try it

1. Click **Toggle direction**. The `Flex` container switches between row and column layouts.
2. Watch the three tiles, One, Two, and Three, reflow. The `8 px` gap swaps between the column and row axes.

Alignment and child fits stay fixed. The demo does not expose `Flexible` fit controls.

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
