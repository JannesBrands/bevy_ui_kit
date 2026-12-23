# Padding

`Padding` adds inset space around its children. It mirrors Flutter's `Padding` and `EdgeInsets` family. Use it to push content inward from the edges of its box.

## Usage

Wrap your content in a `Padding` value, then spawn it as usual. The `UiRect` type is re-exported by the layout module.

## Options

| Method | Effect |
| --- | --- |
| `Padding::new(px)` | Uniform insets on all sides. |
| `Padding::all(px)` | Uniform insets on all sides. |
| `Padding::xy(x, y)` | Sets the horizontal and vertical insets. |
| `Padding::symmetric(horizontal, vertical)` | Sets axis pairs. |
| `Padding::only(left, top, right, bottom)` | Sets physical edges. |
| `Padding::directional(start, top, end, bottom)` | Sets direction-aware edges. |
| `Padding::rect(UiRect)` | Uses an explicit rectangle. |

## Behaviour

- Physical insets never change under right-to-left layout.
- Directional insets resolve at spawn. First against `.text_direction(TextDirection)`. Then against an ambient `Directionality`. Then left-to-right as the fallback.
- In RTL, the `start` inset lands on the physical right edge. The `end` inset lands on the left.
- Negative or non-finite numeric edges clamp to `0.0` and assert in debug builds.
- The same non-negative contract applies to `Styled::padding`, `.padding_xy`, and `.padding_rect`.
- Padding is inner space. It grows the box and pushes children inward.
- `Styled::margin(px)` is the outer gap outside the border. Finite negative margins are allowed, as a Bevy/Taffy extension. Flutter asserts non-negative margins.
- It is layout-only and adds no semantics. Generous insets keep text and interactive targets comfortable to read and press.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-padding" title="Padding interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-padding)

## Try it

- The demo's Content child sits inside a box built with `Padding::directional`.
- Click **Cycle padding** to cycle the horizontal insets among `24/8`, `8/24`, and `14/14`.
- The `12 px` top and `16 px` bottom insets stay fixed. Watch the centered Content child resize.
- The demo has no per-side sliders, RTL toggle, or padding-mode selector.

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
