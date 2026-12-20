# Padding

`Padding` adds inset space around its children and mirrors Flutter's `Padding` and `EdgeInsets` family. Construct it with `Padding::new(px)` or `Padding::all(px)` for uniform insets, `Padding::xy(x, y)` or `Padding::symmetric(horizontal, vertical)` for axis pairs, `Padding::only(left, top, right, bottom)` for physical edges, `Padding::directional(start, top, end, bottom)` for direction-aware edges, or `Padding::rect(UiRect)` from an explicit rectangle. The `UiRect` type is re-exported by the layout module.

Physical insets never change under right-to-left layout. Directional insets resolve at spawn against `.text_direction(TextDirection)`, then an ambient `Directionality`, then left-to-right as the fallback: in RTL the `start` inset lands on the physical right edge and `end` on the left. Negative or non-finite numeric edges clamp to `0.0` and assert in debug builds; the same non-negative contract applies to `Styled::padding`, `.padding_xy`, and `.padding_rect`.

Padding is inner space that grows the box and pushes children inward; `Styled::margin(px)` is the outer gap outside the border, and finite negative margins are allowed as a Bevy/Taffy extension even though Flutter asserts non-negative margins. Padding is layout-only and adds no semantics, but generous insets keep text and interactive targets comfortable to read and press.

In the demo, the Content child sits inside a box built with `Padding::directional`; click **Cycle padding** to cycle the horizontal insets among 24/8, 8/24, and 14/14 while the 12 px top and 16 px bottom insets stay fixed.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-padding" title="Padding interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-padding)

## Try it

Click **Cycle padding** to alternate the box's left/right padding between 24/8, 8/24, and 14/14 while top stays 12 and bottom stays 16, and watch the centered Content child resize. The demo has no per-side sliders, RTL toggle, or padding-mode selector.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_padding(mut commands: Commands) {
    Padding::directional(16.0, 8.0, 8.0, 8.0)
        .text_direction(TextDirection::Ltr)
        .child(
            Container::new()
                .padding(12.0)
                .rounded(8.0)
                .bg(Color::srgb(0.18, 0.22, 0.30))
                .child(UiText::new("Padded content")),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Container](container.md)
- [Directionality](directionality.md)
