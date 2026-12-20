# FadeInImage

`FadeInImage` overlays a target image on a placeholder and reveals it with an opacity transition. Create it with `FadeInImage::new(placeholder, image)` using two `Handle<Image>` values. The placeholder sizes the box, while the target image is positioned absolutely over it and starts transparent. Defaults mirror Flutter: a 700 ms `EaseIn` fade-in, a 300 ms `EaseOut` placeholder fade-out, and `UiImageFit::Contain`. Configure `.duration(...)`, `.fade_out_duration(...)`, `.curve(...)`, `.fade_out_curve(...)`, `.transition(FadeInImageTransition::Sequential | FadeInOver)`, `.fit(...)`, and `.placeholder_fit(...)`.

Asset loading is host-owned in Bevy, so call `FadeInImageState::reveal()` from an image-load observer or when the texture is already available. `reveal_with(duration, curve)` overrides the fade-in timing for that reveal, and `reveal_from(from)` starts from an explicit opacity. `progress()` and `placeholder_progress()` expose the rendered opacities. In the default `Sequential` mode the placeholder fades out first and the target fade is delayed by the fade-out duration; in `FadeInOver` mode the placeholder stays opaque while the target fades in on top. Completion emits `AnimatedPrimitiveCompleted` once both fades finish, normally when the target finishes fading in.

The demo loads `sprites/dot.png` as both a blue-grey tinted placeholder and the target image inside a `190×190` box. **Reveal / replay** resets both fades and reveals from `0.0`, using a `0.35 s` `EaseOut` placeholder fade and a `0.8 s` `EaseIn` target fade; **Toggle transition mode** switches between `Sequential` and `FadeInOver` for the next reveal, and the status line describes the mode and completion. Under `UiMotionConfig`, timed fades follow `ReducedMotionStyle::Scale` or `Snap`. `placeholderScale`, error builders, and semantic options from Flutter are not modelled; the placeholder controls the box size, so supply images with compatible layout dimensions.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-fadeinimage" title="FadeInImage interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-fadeinimage)

## Try it

Press **Reveal / replay** to restart from the placeholder and watch the hand-over to the target image. Press **Toggle transition mode**, then press **Reveal / replay** again to compare `Sequential` (placeholder fades for `0.35 s` before the target fades over `0.8 s`) with `FadeInOver` (the placeholder stays while the target fades in on top), watching the status line for the selected mode and completion.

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
