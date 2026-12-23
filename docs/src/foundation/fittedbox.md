# FittedBox

`FittedBox` scales and positions a single child inside itself. It mirrors Flutter's `FittedBox`. Use it to fit a child to a box.

## Usage

Start with `FittedBox::new()`. Add one child.

## Options

| Method | Effect |
| --- | --- |
| `.fit(FittedBoxFit)` | Sets how the child scales. The default is `Contain`. |
| `.alignment(Alignment)` | Sets the position. The default is centred. |
| `.clip(bool)` | Sets clipping. The default is `clip(false)`. |

Defaults follow Flutter. The default clip behaviour is `Clip.none`. `.clip(true)` maps to a hard edge clip.

`FittedBoxFit` values:

`Contain` scales uniformly to fit entirely. It is the default. `Cover` scales uniformly to cover. It crops overflow. `Fill` distorts the child to fill.
`FitWidth` shows the full width. It crops or letterboxes vertically. `FitHeight` shows the full height. It crops or letterboxes horizontally.
- `None` never scales. It crops or letterboxes.
- `ScaleDown` shrinks to fit. It never enlarges.

## Behaviour

The child is laid out once at natural size. It uses unbounded constraints. It is not resized. `sync_fitted_boxes_system` applies a `UiTransform` scale to the child root. It adds centre-pivot-compensated translation.

`ComputedNode` stays at natural size. Picking follows the transform. The pass runs in `PostLayout`. Fitting settles one layout pass after a resize.
- The outer box owns extents only when both axes are auto.

In the demo, the FITTED label sits inside a fixed `180×70` box. Alignment stays centred. Clipping stays off.

## Limitations

- Only the first child root is fitted. Extra children stay at natural size in the inner row.
- An absolutely positioned first child is measured. It is not transformed.
- A transform on the child root loses its translation and scale to the fit. Compose transforms on a wrapper inside instead.
- Antialiased clip modes have no `bevy_ui` equivalent.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-fittedbox" title="FittedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-fittedbox)

## Try it

1. Click **Cycle fit**. The fixed `180×70` box moves through `Contain`, `Cover`, `FitWidth`, and `Fill`, then back to `Contain`.
2. Watch the `44 pt` FITTED label scale and crop.

The demo has no sizing controls. It has no alignment or clipping controls. It has no `FitHeight`, `None`, or `ScaleDown` controls.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_fitted_box(mut commands: Commands) {
    SizedBox::from_size(160.0, 100.0)
        .child(
            FittedBox::new()
                .fit(FittedBoxFit::Contain)
                .alignment(Alignment::Center)
                .clip(true)
                .child(
                    Container::new()
                        .size_px(320.0, 80.0)
                        .rounded(8.0)
                        .bg(Color::srgb(0.24, 0.42, 0.68))
                        .align_items(AlignItems::Center)
                        .justify_content(JustifyContent::Center)
                        .child(UiText::new("Banner")),
                ),
        )
        .spawn_into(&mut commands, None);
}
```

## Related samples

- [AspectRatio](aspectratio.md)
- [TransformBox](transformbox.md)
