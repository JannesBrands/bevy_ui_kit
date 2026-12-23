# Column

`Column` is the vertical flex container. It lays out children from top to bottom. It is the counterpart to `Row`. Use it when you need a vertical stack.

## Usage

Create a `Column` with `Column::new()`. Append children with `ParentElement::child` or `.children(...)`. Combine `Column` with `Styled` padding, backgrounds, and sizes.

## Options

The builder methods mirror `Row`.

| Method | Effect |
| --- | --- |
| `.main_axis_alignment(MainAxisAlignment)` | Sets the alignment along the vertical main axis. |
| `.cross_axis_alignment(CrossAxisAlignment)` | Sets the alignment across the column. The default is `CrossAxisAlignment::Center`. |
| `.main_axis_size(MainAxisSize)` | Sets the main-axis size. The runtime marker records `MainAxisSize::Max` by default. Use `MainAxisSize::Min` to stay content-sized everywhere. |
| `.spacing(px)` | Sets the vertical gap between children. |
| `.text_direction(TextDirection)` | Sets the text direction. |
| `.vertical_direction(VerticalDirection)` | Sets the vertical direction. |
| `.clip(bool)` | Sets whether the column clips its content. |

## Behaviour

- The spawn height stays `auto`.
- With `UiFoundationPlugin` registered, `sync_flex_runtime_system` raises the height to a definite parent's content height.
- An auto-height parent keeps the natural shrink-wrap. Examples are a scrolling page, a card, or a `Wrap` run.
- Inside a bounded parent, the column spreads children over the available height.
- Inside an auto-height parent, the column hugs its content. It does not push following siblings out of view.
- Baseline alignment is defined only on a horizontal main axis. So `CrossAxisAlignment::Baseline` on a vertical column maps to flex-start. This matches Flutter.

## Accessibility

Keep the reading order in the spawn order. Visual alignment does not change the semantic order exposed to assistive technology.

## Limitations

- Runtime sizing writes settle in the next layout pass after children or the parent resize. This is the documented one-pass Bevy/Taffy boundary.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-column" title="Column interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-column)

## Try it

- Click **Cycle alignment**. The column of three tiles (`Top`, `Middle`, `Bottom`) cycles through vertical start, center, end, and space-between.
- The column stays `104 px` high with `6 px` spacing. There are no height, cross-axis, gap, `MainAxisSize`, or child-count controls.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_column(mut commands: Commands) {
    Column::new()
        .spacing(10.0)
        .padding(16.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .main_axis_size(MainAxisSize::Min)
        .child(UiText::new("Section title"))
        .child(
            Container::new()
                .w_px(180.0)
                .h_px(48.0)
                .rounded(8.0)
                .bg(Color::srgb(0.20, 0.55, 0.42)),
        )
        .child(UiText::new("Supporting detail"))
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Row](row.md)
- [Flex](flex.md)
