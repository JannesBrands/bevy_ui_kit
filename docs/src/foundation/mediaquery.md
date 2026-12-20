# MediaQuery

`MediaQuery` in this foundation is a data model rather than a widget wrapper: `MediaQueryData` is the consolidated viewport truth, stored both as an app-wide Bevy `Resource` and, in component form, as `MediaQueryDataComponent` for panes and ancestors that shadow it. `nearest_media_query` walks ancestors for the nearest component and falls back to the resource. `MediaQueryData::new(size, device_pixel_ratio)` starts with Flutter's defaults, and copy-style builders such as `.with_size`, `.with_device_pixel_ratio`, `.with_view_padding`, `.with_padding`, `.with_view_insets`, `.with_text_scaler`, `.with_platform_brightness`, `.with_display_features`, `.with_reduce_motion`, and `.with_bold_text` replace one field each. Read derived values with `.padding()`, which computes `max(0, view_padding - view_insets)` per edge, and `.orientation()`, which reports landscape only when width exceeds height.

`sync_media_query_system` mirrors Bevy `Window` entities for size and pixel ratio, maps inset resources into view padding and transient insets, takes gesture settings from `GestureConfig::touch_slop_dp`, and synchronizes `reduce_motion` with `UiMotionConfig`. Host-fed fields such as `text_scaler`, `display_features`, `display_corner_radii`, platform flags, and spacing overrides are sanitized and preserved. Per-window components are seeded and refreshed from the resource mirror fields, while a pane component keeps its own geometry and host-driven values. The text-style overrides (`bold_text`, line-height scale factor, letter-spacing, and stored word/paragraph spacing) are consumed by `UiText` style sync where supported; word spacing and paragraph spacing are stored data only because Bevy 0.20 has no shaping component for them. `remove_padding`, `remove_view_insets`, `remove_view_padding`, and `remove_display_features` perform Flutter-style surgery for widgets such as safe areas and sub-screens.

There is no aspect-precise dependency tracking like Flutter's `MediaQuery` aspects: consumers read the fields they need from the nearest walk, and change detection is per-component. Fields unsupported by Bevy or lacking a consumer remain documented host-fed data surfaces rather than faked behavior. The builder does not panic on missing data; defaults are zero size, ratio `1.0`, light brightness, traditional navigation, and empty features.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-mediaquery" title="MediaQuery interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-mediaquery)

## Try it

Click **Flip media query** to switch the pane's shadowing `MediaQueryDataComponent` between 316×110 (landscape) with 8 px top/bottom and 10 px left/right view padding and 150×260 (portrait) with 18 px top/bottom and 22 px left/right view padding. The `SafeArea`-wrapped `DeviceOrientationBuilder` label updates as the orientation flips, and no other media-query fields are interactive in the demo.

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
