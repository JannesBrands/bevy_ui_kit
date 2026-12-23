# OrientationBuilder

`OrientationBuilder` rebuilds its subtree when the orientation flips. The flip is between portrait and landscape. Use it to adapt layout to the space the widget receives.

## Usage

Pass a builder with `OrientationBuilder::new(builder)`. The builder receives `(orientation, root, commands)`.

This uses the legacy despawn-then-rebuild path. The old subtree is removed, then built again.

For state that must survive, use `OrientationBuilder::reusing(context, commands)` instead. It receives an `OrientationBuilderContext`. That context holds `orientation`, `constraints`, `root`, `previous_children`, and `direction`.

With `reusing`, children left alive keep focus, scroll, and text state across the flip.

## Options

| Method | Effect |
| --- | --- |
| `OrientationBuilder::new(builder)` | Rebuilds by despawning, then rebuilding. |
| `OrientationBuilder::reusing(context, commands)` | Rebuilds and keeps suitable children alive. |
| `from_arc` | Arc variant of `new`. |
| `reusing_from_arc` | Arc variant of `reusing`. |
| `OrientationBuilderNode::force_rebuild()` | Forces the closure to run again. |

## Behaviour

- Orientation is landscape only when the incoming maximum width is strictly greater than the maximum height.
- A square pair counts as portrait. A fully unbounded pair also counts as portrait.
- The closure runs on the first frame. It runs again only when the orientation flips, the resolved direction changes, the callback instance is replaced, or you call `force_rebuild()`.
- A resize within the same orientation never respawns the subtree.
- Direction is resolved on each pass from the nearest runtime `UiDirectionality` ancestor. It falls back to the spawn-captured direction.
- The direction is pushed around the closure, so adaptively spawned descendants inherit it.
- `Styled` applies to the builder root. The auto root sizes to the rebuilt children.
- Incoming constraints use the same `PostLayout` path as `LayoutBuilder`. They are tightened by the root's own style and deflated by padding and border.

## Limitations

- This describes received space, not a physical screen orientation. For sensor-style device orientation, use `DeviceOrientationBuilder`.
- There is a one-pass rebuild lag after a layout change.
- The closure re-runs only on accepted flips. This keeps steady-state frames cheap, but a same-orientation resize does not rebuild.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-orientationbuilder" title="OrientationBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-orientationbuilder)

## Try it

- Click **Flip stage size** to switch the stage between `300×110` (landscape) and `150×190` (portrait).
- Watch the rebuilt Orientation label and background color update.
- The demo has no drag-resize, rebuild counter, legacy/reusing toggle, or force-rebuild control.

## Minimal example

```rust
OrientationBuilder::new(|orientation, root, commands| {
    let label = UiText::new("Adaptive");
    match orientation {
        MediaQueryOrientation::Landscape => {
            Row::new().child(label).spawn_into(commands, Some(root))
        }
        MediaQueryOrientation::Portrait => {
            Column::new().child(label).spawn_into(commands, Some(root))
        }
    };
})
.spawn_into(commands, Some(parent));
```
