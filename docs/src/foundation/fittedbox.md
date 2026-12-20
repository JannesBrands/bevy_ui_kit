# FittedBox

`FittedBox` scales and positions a single child inside itself, mirroring Flutter's `FittedBox`. Start with `FittedBox::new()` and configure `.fit(FittedBoxFit)`, `.alignment(Alignment)`, and `.clip(bool)`. `FittedBoxFit` provides `Contain` (the default, scale uniformly to fit entirely), `Cover` (scale uniformly to cover and crop overflow), `Fill` (distort to fill), `FitWidth`, `FitHeight`, `None` (never scale, crop or letterbox), and `ScaleDown` (shrink to fit but never enlarge). Defaults follow Flutter: contain fit, centered alignment, and `clip(false)`, since Flutter's default clip behavior is `Clip.none`; `.clip(true)` maps to a hard edge clip because antialiased clip modes have no `bevy_ui` equivalent.

The child is laid out once at natural size with unbounded constraints and is not resized: `sync_fitted_boxes_system` reproduces the paint transform with a `UiTransform` scale and center-pivot-compensated translation on the child root, keeping `ComputedNode` at natural size, and picking follows the transform. That pass runs in `PostLayout`, so fitting settles one layout pass after a resize, and the outer box owns extents only when both axes are auto. Only the first child root is fitted; extra children remain at natural size in the inner row, and an absolutely positioned first child is measured but not transformed. A transform on the child root itself loses its translation and scale to the fit, so compose transforms on a wrapper inside instead.

In the demo, the FITTED label sits inside a fixed 180×70 box; click **Cycle fit** to cycle its `FittedBoxFit` mode through `Contain`, `Cover`, `FitWidth`, `Fill`, and back to `Contain`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-fittedbox" title="FittedBox interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-fittedbox)

## Try it

Click **Cycle fit** to cycle the fixed 180×70 box through `Contain`, `Cover`, `FitWidth`, and `Fill` and watch the 44 pt FITTED label scale and crop. Alignment stays centered and clipping stays off; the demo has no sizing, alignment, clipping, `FitHeight`, `None`, or `ScaleDown` controls.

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
