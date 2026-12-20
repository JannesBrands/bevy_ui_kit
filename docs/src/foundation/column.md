# Column

`Column` is the vertical flex container and the counterpart to `Row`. It defaults to `CrossAxisAlignment::Center` and records `MainAxisSize::Max` in its runtime marker, yet its spawn height stays `auto`: with `UiFoundationPlugin` registered, `sync_flex_runtime_system` raises the height to a definite parent's content height, while an auto-height parent such as a scrolling page, card, or `Wrap` run keeps the natural shrink-wrap. Call `.main_axis_size(MainAxisSize::Min)` to opt out and stay content-sized everywhere. The other builders mirror `Row`: `.main_axis_alignment(MainAxisAlignment)`, `.cross_axis_alignment(CrossAxisAlignment)`, `.spacing(px)` for the vertical gap, `.text_direction(TextDirection)`, `.vertical_direction(VerticalDirection)`, and `.clip(bool)`.

Because baseline alignment is defined only on a horizontal main axis, `CrossAxisAlignment::Baseline` on a vertical column maps to flex-start, matching Flutter. Combine `Column` with `Styled` padding, backgrounds, and sizes, and append children with `ParentElement::child` or `.children(...)`. Keep reading order in the spawn order; visual alignment does not change the semantic order exposed to assistive technology. Runtime sizing writes settle in the next layout pass after children or the parent resize, the documented one-pass Bevy/Taffy boundary.

Inside a bounded parent the column spreads children over the available height; inside an auto-height parent it hugs its content instead of pushing following siblings out of view.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-column" title="Column interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-column)

## Try it

Click **Cycle alignment** to cycle the column of three tiles (Top, Middle, Bottom) through vertical start, center, end, and space-between. The column stays 104 px high with 6 px spacing; there are no height, cross-axis, gap, `MainAxisSize`, or child-count controls.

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
