# FadeInImage

`FadeInImage` overlays a target image on a placeholder. It reveals the target with an opacity transition. Use it while an image loads.

## Usage

Create it with `FadeInImage::new(placeholder, image)`. Both values are `Handle<Image>`.

The placeholder sizes the box. The target image sits absolutely over it. The target starts transparent.

Asset loading is host-owned in Bevy. Call `FadeInImageState::reveal()` from an image-load observer. Call it when the texture is already available instead.

## Options

Defaults mirror Flutter.

| Method | Effect |
| --- | --- |
| `.duration(...)` | Sets the fade-in duration. The default is `700 ms`. |
| `.curve(...)` | Sets the fade-in curve. The default is `EaseIn`. |
| `.fade_out_duration(...)` | Sets the placeholder fade-out duration. The default is `300 ms`. |
| `.fade_out_curve(...)` | Sets the placeholder fade-out curve. The default is `EaseOut`. |
| `.transition(FadeInImageTransition::Sequential \| FadeInOver)` | Sets the transition mode. The default is `Sequential`. |
| `.fit(...)` | Sets the target fit. The default is `UiImageFit::Contain`. |
| `.placeholder_fit(...)` | Sets the placeholder fit. |

## Behaviour

- `reveal_with(duration, curve)` overrides the fade-in timing for that reveal.
- `reveal_from(from)` starts from an explicit opacity.
- `progress()` and `placeholder_progress()` expose the rendered opacities.
In `Sequential` mode, the placeholder fades out first. The target fade waits for the fade-out duration. In `FadeInOver` mode, the placeholder stays opaque. The target fades in on top of it.
- Completion emits `AnimatedPrimitiveCompleted` once both fades finish. This is normally when the target finishes fading in.
- Under `UiMotionConfig`, timed fades follow `ReducedMotionStyle::Scale` or `Snap`.

In the demo, `sprites/dot.png` is both placeholder and target. The placeholder has a blue-grey tint. Both sit in a `190×190` box.

**Reveal / replay** resets both fades and reveals from `0.0`, with a `0.35 s` `EaseOut` placeholder fade and a `0.8 s` `EaseIn` target fade. **Toggle transition mode** switches between `Sequential` and `FadeInOver` for the next reveal. The status line describes the mode and completion.

## Limitations

- `placeholderScale` is not modelled.
- Error builders are not modelled.
- Semantic options from Flutter are not modelled.
- The placeholder controls the box size. Supply images with compatible layout dimensions.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-fadeinimage" title="FadeInImage interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-fadeinimage)

## Try it

1. Press **Reveal / replay**. Restart from the placeholder. Watch the hand-over to the target image.
2. Press **Toggle transition mode**.
3. Press **Reveal / replay** again. Compare the modes. In `Sequential`, the placeholder fades for `0.35 s`. The target then fades over `0.8 s`. In `FadeInOver`, the placeholder stays while the target fades in on top.
4. Watch the status line. It shows the selected mode and completion.

## Minimal example

```rust
use bevy::asset::Handle;
use bevy::image::Image;
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::{FadeInImageState, FadeInImageTransition};

#[derive(Component)]
struct HeroImage;

fn spawn_fade_in(mut commands: Commands, assets: Res<AssetServer>) {
    let placeholder: Handle<Image> = assets.load("placeholder.png");
    let image: Handle<Image> = assets.load("photo.png");
    let entity = FadeInImage::new(placeholder, image)
        .duration(0.5)
        .fade_out_duration(0.2)
        .transition(FadeInImageTransition::Sequential)
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(HeroImage);
}

fn reveal(mut images: Query<&mut FadeInImageState, With<HeroImage>>) {
    for mut state in &mut images {
        state.reveal();
    }
}
```
