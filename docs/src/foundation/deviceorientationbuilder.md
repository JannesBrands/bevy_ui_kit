# DeviceOrientationBuilder

`DeviceOrientationBuilder` rebuilds its subtree from the device or pane orientation published by the media query. It is equivalent to Flutter's `DeviceOrientationBuilder`. Use it to respond to simulated foldable or window orientation changes, even when the widget's own box is stretched to fill available space.

## Usage

Create the builder with `DeviceOrientationBuilder::new(builder)`. Its closure receives `(orientation, root, commands)`.

## Options

| Method | Effect |
| --- | --- |
| `DeviceOrientationBuilder::new(builder)` | Its closure receives `(orientation, root, commands)`. |
| `DeviceOrientationBuilder::reusing(context, commands)` | For entity-preserving flips. |

The reusing context is `DeviceOrientationBuilderContext`. It has `orientation`, `root`, `previous_children`, and `direction`.

## Behaviour

- This widget reads `nearest_media_query`. Unlike `OrientationBuilder`, it does not derive orientation from incoming layout constraints.
- A `MediaQueryDataComponent` on a pane or ancestor shadows the app-wide `MediaQueryData` resource.
- The orientation is landscape only when the media query's logical width is greater than its height.
- With no source at all, portrait defaults apply.
- The reusing context intentionally carries no `BoxConstraints`. The orientation comes from media data, not constraints.
- Legacy builders despawn previous children on each accepted flip. Reusing builders receive the previous generation and choose what survives. This preserves focus, scroll, and text state.
- The closure runs on the first frame. It re-runs only when:
  1. The media-query orientation flips.
  2. The resolved text direction changes.
  3. The callback is replaced.
  4. `DeviceOrientationBuilderNode::force_rebuild()` is invoked.
- The update system runs in `PostLayout`. It runs after the media-query sync publishes this frame's window and resource values.
- Direction resolution matches `LayoutBuilder`. It uses the nearest runtime `UiDirectionality` ancestor. It falls back to the spawn-captured direction. The direction is re-pushed around the closure.

## Limitations

- Bevy and winit do not report a physical device orientation. The value is host-fed through media-query data. There is no sensor polling.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-deviceorientationbuilder" title="DeviceOrientationBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-deviceorientationbuilder)

## Try it

- Click **Flip media query**. The pane's `MediaQueryDataComponent` switches between `300×104` (landscape) and `104×300` (portrait). Watch the `Device` label and background color update.
- The widget box stays `300×104`. The demo has no frame-resize or reusing-mode controls.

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
