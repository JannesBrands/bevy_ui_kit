# Spacer

`Spacer` is an empty flex filler, equivalent to Flutter's `Spacer`. Use it inside a `Row`, `Column`, or `Flex` to push children to the far end or to set gaps between groups.

## Usage

Create it with `Spacer::new()` or `Spacer::flex(factor)`. Add it as a child of a flex parent.

The classic use is a toolbar. Place a title or leading controls first. Add a spacer. Then place trailing actions so they align to the far end while the middle stays flexible.

Weighted spacers can also push groups to intermediate positions.

## Options

- `Spacer::new()` creates a spacer with `flex_grow` set to `1.0`.
- `Spacer::flex(factor)` assigns a different positive weight.

The factor must be finite and positive. Zero, negative, or non-finite values assert in debug builds. They are clamped to `0.0` in release.

## Behaviour

`Spacer` is a leaf widget. It implements `Styled` and `IntoUiElement` but not `ParentElement`. So it owns no children and paints nothing.

Inside a `Row`, `Column`, or `Flex` it absorbs leftover space on the main axis. This happens after fixed children, padding, and gaps are measured. Multiple spacers divide that space according to their flex factors.

`Spacer` relies on a bounded flex parent to have free space. Under an unbounded main axis or outside a flex parent there is nothing to grow into. So it contributes no visual size.

In the demo, tiles `A`, `B`, and `C` sit in a row with two spacers between them. Click **Cycle spacer flex** to change the first spacer's flex factor. Watch the gaps shift around the fixed-size tiles.

## Accessibility

A spacer has no children or labels. It adds no accessibility nodes and cannot receive focus.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-spacer" title="Spacer interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-spacer)

## Try it

1. Click **Cycle spacer flex**. The first spacer's factor cycles through `1`, `3`, and `0.5`. The second spacer stays at `1`.
2. Watch the three tiles (`A`, `B`, `C`) shift as the leftover width is redistributed.
3. Note the limits. The row width is fixed. The demo has no weight slider or add/remove controls.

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
