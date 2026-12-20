# DeviceOrientationBuilder

`DeviceOrientationBuilder` rebuilds its subtree from the device or pane orientation published by the media query, equivalent to Flutter's `DeviceOrientationBuilder`. Unlike `OrientationBuilder`, which derives orientation from incoming layout constraints, this widget reads `nearest_media_query`: a `MediaQueryDataComponent` on a pane or ancestor shadows the app-wide `MediaQueryData` resource, and the orientation is landscape only when the media query's logical width is greater than its height. Bevy and winit do not report a physical device orientation, so the value is host-fed through media-query data; there is no sensor polling. With no source at all, portrait defaults apply.

Create the builder with `DeviceOrientationBuilder::new(builder)`, whose closure receives `(orientation, root, commands)`, or with `DeviceOrientationBuilder::reusing(context, commands)` for entity-preserving flips. The reusing context is `DeviceOrientationBuilderContext` with `orientation`, `root`, `previous_children`, and `direction`; because the orientation comes from media data rather than constraints, it intentionally carries no `BoxConstraints`. Legacy builders despawn previous children on each accepted flip, while reusing builders receive the previous generation and choose what survives, preserving focus, scroll, and text state.

The closure runs on the first frame and re-runs only when the media-query orientation flips, when the resolved text direction changes, when the callback is replaced, or when `DeviceOrientationBuilderNode::force_rebuild()` is invoked. The update system runs in `PostLayout` after the media-query sync publishes this frame's window and resource values. Direction resolution matches `LayoutBuilder`: nearest runtime `UiDirectionality` ancestor, falling back to the spawn-captured direction, re-pushed around the closure. Use this builder to respond to simulated foldable or window orientation changes even when the widget's own box is stretched to fill available space.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-deviceorientationbuilder" title="DeviceOrientationBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-deviceorientationbuilder)

## Try it

Click **Flip media query** to switch the pane's `MediaQueryDataComponent` between 300×104 (landscape) and 104×300 (portrait) and watch the Device label and background color update. The widget box stays 300×104, and the demo has no frame-resize or reusing-mode controls.

## Minimal example

```rust
DeviceOrientationBuilder::new(|orientation, root, commands| {
    let label = match orientation {
        MediaQueryOrientation::Landscape => "Device landscape",
        MediaQueryOrientation::Portrait => "Device portrait",
    };
    UiText::new(label).spawn_into(commands, Some(root));
})
.spawn_into(commands, Some(parent));
```
