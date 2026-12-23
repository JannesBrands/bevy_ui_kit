# UiImage + UiImageFit

`UiImage` shows an image from a `Handle<Image>`. Use it for a simple image that fills or fits its node.

It wraps Bevy `ImageNode` with a reusable `UiStyle`.

## Usage

Construct it with `UiImage::new(handle)`.

`handle` is a `Handle<Image>`.

Size and style the node through `Styled`.

Examples are `.size_px(width, height)`, `.rounded(radius)`, and background and border helpers.

Image-specific methods are listed under Options.

Image loading is owned by the Bevy asset pipeline.

The widget references the handle and spawns immediately.

How quickly the asset appears depends on that pipeline.

## Options

| Method | Effect |
| --- | --- |
| `.fit(UiImageFit)` | Sets `Contain` or `Fill`. |
| `.fill()` | Convenience fit method. |
| `.tint(Color)` | Multiplies every texel through `ImageNode::color` with a blend mode. |
| `.opacity(f32)` | Multiplies tint alpha, clamped to `0.0..=1.0` and sanitized. |
| `.flip_x(bool)` | Mirrors the texture horizontally. |
| `.flip_y(bool)` | Mirrors the texture vertically. |

## Behaviour

The default fit is `UiImageFit::Contain`.

It matches Bevy `NodeImageMode::Auto`.

The texture preserves its aspect ratio and fits inside the node.

`UiImageFit::Fill` maps to `NodeImageMode::Stretch`.

It stretches the texture to the node bounds and ignores aspect ratio.

Layout size still follows the image like Flutter `Image`:

- With no explicit size, the node takes the natural image size.
- With only a width or only a height, the other dimension follows the aspect ratio.
- Only an explicit width *and* height distort into exactly that box.

`.opacity(...)` multiplies the tint alpha.

Use `.opacity` on `UiImage` for image tint alpha.

`Styled::opacity` is distinct. It writes node style opacity.

Flipping mirrors the texture without changing layout bounds.

The entity carries `ImageNode`.

## Accessibility

The entity gets no text or semantics.

Provide an alternative label via an ancestor or adjacent `UiText` when the image conveys meaning.

## Limitations

Only two fit modes are exposed: `Contain` and `Fill`.

They are limited to the subset Bevy UI can express natively.

Flutter-style cover, fit-width, fit-height, none, or scale-down are not separate enum values here.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-uiimage-uiimagefit" title="UiImage + UiImageFit interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-uiimage-uiimagefit)

## Try it

- Click `Fit` to toggle `Contain` and `Fill`.
- Click `Size` to cycle `240×140`, `140×140`, `300×120`, and `180×180` px.
- Click `Tint` to cycle white, warm, cool, and white `45%`.
- Click `Flip X` or `Flip Y` to mirror the image.

The status line summarizes fit, size, tint, and flip state.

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
