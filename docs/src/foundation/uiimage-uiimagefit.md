# UiImage + UiImageFit

`UiImage` is a lightweight image primitive wrapping Bevy's `ImageNode` with a reusable `UiStyle`. Construct it with `UiImage::new(handle)` where `handle` is a `Handle<Image>`, then size and style the node through `Styled`, for example `.size_px(width, height)`, `.rounded(radius)`, or background and border helpers. Image-specific methods are `.fit(UiImageFit)`, the convenience `.fill()`, `.tint(Color)`, `.opacity(f32)`, `.flip_x(bool)`, and `.flip_y(bool)`. The default fit is `UiImageFit::Contain`, matching Bevy's `NodeImageMode::Auto`: the texture preserves its aspect ratio and fits inside the node. `UiImageFit::Fill` maps to `NodeImageMode::Stretch`, stretching the texture to the node bounds and ignoring aspect ratio. Its layout size still follows the image like Flutter's `Image`: with no explicit size the node takes the natural image size, with only a width or only a height the other dimension follows the aspect ratio, and only an explicit width *and* height distort the texture into exactly that box. Those are the two fit modes this foundation exposes, deliberately limited to the subset Bevy UI can express natively; Flutter-style cover, fit-width, fit-height, none, or scale-down variants are not separate enum values here.

Tint multiplies every texel through `ImageNode::color` with a blend mode, and `.opacity(...)` multiplies the tint alpha, clamped into `0.0..=1.0` and sanitized. Note that the inherent image opacity setter is distinct from `Styled::opacity`, which writes node style opacity; use `.opacity` on `UiImage` for image tint alpha. Flipping mirrors the texture horizontally or vertically without changing layout bounds. The entity itself carries `ImageNode` and is not given any text or semantics, so provide an alternative label via an ancestor or adjacent `UiText` when the image conveys meaning. Image loading and how quickly the asset appears are owned by Bevy's asset pipeline; the widget simply references the handle and spawns immediately.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uiimage-uiimagefit" title="UiImage + UiImageFit interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uiimage-uiimagefit)

## Try it

Click Fit to toggle Contain and Fill, Size to cycle 240×140, 140×140, 300×120, and 180×180 px, Tint to cycle white, warm, cool, and white 45%, and Flip X or Flip Y to mirror the image. The status line summarizes fit, size, tint, and flip state.

## Minimal example

```rust
UiImage::new(image_handle)
    .fit(UiImageFit::Contain)
    .size_px(240.0, 160.0)
    .tint(Color::WHITE)
    .opacity(1.0)
    .flip_x(false)
    .flip_y(false)
    .rounded(12.0)
    .spawn_into(commands, Some(parent));
```
