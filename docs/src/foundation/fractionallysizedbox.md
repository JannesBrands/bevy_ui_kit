# FractionallySizedBox

`FractionallySizedBox` sizes its child to a fraction of the available space and aligns it, mirroring Flutter's `FractionallySizedBox`. Use it to make a child take a proportion of its parent instead of a fixed pixel size.

## Usage

Construct it with `FractionallySizedBox::new()`. Use `FractionallySizedBox::uniform(factor)` for the same fraction on both axes, or set `.width_factor(f32)` and `.height_factor(f32)` individually.

## Options

| Method | Effect |
| --- | --- |
| `.width_factor(f32)` | Set the width as a fraction of the available width. |
| `.height_factor(f32)` | Set the height as a fraction of the available height. |
| `.alignment(Alignment)` | Position the child inside the box. Defaults to `Alignment::Center`. |

An axis with no factor passes the incoming constraint through unchanged. Negative or non-finite factors clamp to zero.

## Behaviour

The runtime marker `FractionalSizedBoxNode` lets `sync_sizing_boxes_system` size an inner fractional node in pixels to `factor * parent content` on definite axes, one layout pass later, and tighten the child onto it.

Under loose constraints, a `0.5` box in an 800-wide parent is 400 wide rather than 800. On an indefinite axis, the inner percentage resolves to the child's own size and the box shrink-wraps.

The outer box shows overflow by default for fractional children. Factors above one therefore remain visible unless the host sets clipping.

In the demo, click **Cycle fractions** to resize the `Fraction` child inside a 300×122 parent. Starting from 0.5×0.75, clicks move to 0.8×0.45 and then alternate with 0.35×0.9.

## Accessibility

Fractional sizing is visual layout. Ensure text remains legible at small fractions and test large text scaling.

## Limitations

Continuous `Alignment::Custom` is positioned fractionally here. It does not snap to a discrete alignment. A factor above `1.0` keeps its full inner extent and overflows the outer box, which is capped at the parent extent at runtime.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-fractionallysizedbox" title="FractionallySizedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-fractionallysizedbox)

## Try it

1. Click **Cycle fractions** to move the 300×122 parent's `Fraction` child from its initial 0.5×0.75 factors to 0.8×0.45.
2. Click it again to alternate with 0.35×0.9.

Alignment stays centered and the parent size stays fixed. The demo has no factor sliders, alignment control, or values above 1.0.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_fractional(mut commands: Commands) {
    Container::new()
        .size_px(240.0, 160.0)
        .rounded(12.0)
        .bg(Color::srgb(0.16, 0.19, 0.26))
        .child(
            FractionallySizedBox::new()
                .width_factor(0.6)
                .height_factor(0.5)
                .alignment(Alignment::Center)
                .child(
                    Container::new()
                        .w_full()
                        .h_full()
                        .rounded(8.0)
                        .bg(Color::srgb(0.20, 0.52, 0.42))
                        .align_items(AlignItems::Center)
                        .justify_content(JustifyContent::Center)
                        .child(UiText::new("60% × 50%")),
                ),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [Align](align.md)
- [AspectRatio](aspectratio.md)
