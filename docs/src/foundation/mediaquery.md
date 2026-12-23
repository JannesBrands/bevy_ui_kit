# MediaQuery

`MediaQuery` here is a data model, not a widget wrapper. `MediaQueryData` holds the viewport truth for your UI. Use the nearest copy to read size, padding, brightness, and similar values.

## Usage

`MediaQueryData` is stored in two ways. It is an app-wide Bevy `Resource`. It can also be a `MediaQueryDataComponent` on a pane or ancestor that shadows the resource.

Start with `MediaQueryData::new(size, device_pixel_ratio)`. This uses Flutter's defaults and then replaces one field per builder call.

To read values, call `nearest_media_query`. It walks up the ancestors and returns the nearest component. If there is none, it falls back to the resource.

## Options

Each builder below returns a copy with one field replaced.

| Method | Effect |
| --- | --- |
| `.with_size` | Replaces `size`. |
| `.with_device_pixel_ratio` | Replaces `device_pixel_ratio`. |
| `.with_view_padding` | Replaces `view_padding`. |
| `.with_padding` | Sets the derived padding, by adjusting `view_padding`. |
| `.with_view_insets` | Replaces `view_insets`. |
| `.with_text_scaler` | Replaces `text_scaler`. |
| `.with_platform_brightness` | Replaces `platform_brightness`. |
| `.with_display_features` | Replaces `display_features`. |
| `.with_reduce_motion` | Replaces `reduce_motion`. |
| `.with_bold_text` | Replaces `bold_text`. |

Use these derived reads:

- `.padding()` gives `max(0, view_padding - view_insets)` for each edge.
- `.orientation()` gives landscape only when width is greater than height.

Use these removals for safe areas and sub-screens. They follow Flutter's approach: `remove_padding`, `remove_view_insets`, `remove_view_padding`, and `remove_display_features`.

## Behaviour

The `sync_media_query_system` keeps the data up to date.

- It mirrors Bevy `Window` entities for size and pixel ratio.
- It maps inset resources into view padding and transient insets.
- It takes gesture settings from `GestureConfig::touch_slop_dp`.
- It syncs `reduce_motion` with `UiMotionConfig`.
- Host-fed fields are cleaned up and kept: `text_scaler`, `display_features`, `display_corner_radii`, platform flags, and spacing overrides.
- Per-window components are seeded and refreshed from the resource mirror fields. A pane component keeps its own geometry and host-driven values.
- Text-style overrides reach `UiText` style sync where supported. These are `bold_text`, the line-height scale factor, letter-spacing, and stored word and paragraph spacing.
- Word spacing and paragraph spacing are stored data only. Bevy `0.20` has no shaping component for them.

## Limitations

- There is no per-aspect dependency tracking, as in Flutter's `MediaQuery`. Each consumer reads the fields it needs. Change detection is per component.
- Fields that Bevy does not support, or that have no consumer, stay as documented host-fed data. Their behaviour is not faked.
- Missing data does not panic. The defaults are zero size, ratio `1.0`, light brightness, traditional navigation, and empty features.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-mediaquery" title="MediaQuery interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-mediaquery)

## Try it

- Click **Flip media query** to switch the pane's shadowing `MediaQueryDataComponent`.
- One state is `316×110` (landscape), with `8 px` top and bottom and `10 px` left and right view padding.
- The other state is `150×260` (portrait), with `18 px` top and bottom and `22 px` left and right view padding.
- Watch the `SafeArea`-wrapped `DeviceOrientationBuilder` label update. No other media-query fields are interactive in the demo.

## Minimal example

```rust
commands.entity(pane).insert(MediaQueryDataComponent::new(
    MediaQueryData::new(Vec2::new(800.0, 600.0), 2.0)
        .with_view_padding(SafeAreaInsets::all(24.0))
        .with_platform_brightness(PlatformBrightness::Dark)
        .with_text_scaler(TextScaler::clamped_max(1.3))
        .with_reduce_motion(true),
));
```
