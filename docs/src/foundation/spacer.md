# Spacer

`Spacer` is an empty flex filler equivalent to Flutter's `Spacer`. `Spacer::new()` creates a child with `flex_grow` set to `1.0`, and `Spacer::flex(factor)` assigns a different positive weight. It is a leaf widget implementing `Styled` and `IntoUiElement` but not `ParentElement`, so it owns no children and paints nothing. Inside a `Row`, `Column`, or `Flex` it absorbs leftover space on the main axis after fixed children, padding, and gaps are measured; multiple spacers divide that space according to their flex factors.

The classic use is a toolbar: place a title or leading controls first, add a spacer, then place trailing actions so they align to the far end while the middle stays flexible. Weighted spacers can also push groups to intermediate positions. `Spacer` relies on a bounded flex parent to have free space; under an unbounded main axis or outside a flex parent there is nothing to grow into, so it contributes no visual size. Its factor must be finite and positive: zero, negative, or non-finite values assert in debug builds and are clamped to `0.0` in release.

Because a spacer has no children or labels, it adds no accessibility nodes and cannot receive focus. In the demo, tiles A, B, and C sit in a row with two spacers between them; click **Cycle spacer flex** to change the first spacer's flex factor and watch the gaps shift around the fixed-size tiles.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-spacer" title="Spacer interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-spacer)

## Try it

Click **Cycle spacer flex** to cycle the first spacer's factor through 1, 3, and 0.5 while the second spacer stays at 1, and watch the three tiles (A, B, C) shift as the leftover width is redistributed. The row width is fixed and the demo has no weight slider or add/remove controls.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_toolbar(mut commands: Commands) {
    Row::new()
        .padding_xy(12.0, 8.0)
        .child(UiText::new("Toolbar"))
        .child(Spacer::new())
        .child(
            Container::new()
                .size_px(32.0, 32.0)
                .rounded(16.0)
                .bg(Color::srgb(0.26, 0.45, 0.86)),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Expanded](expanded.md)
- [Row](row.md)
