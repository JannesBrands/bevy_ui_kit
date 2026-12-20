# OrientationBuilder

`OrientationBuilder` rebuilds its subtree when the parent's constraint orientation flips between portrait and landscape. The orientation is derived exactly like Flutter: landscape when the incoming constraint maximum width is strictly greater than its maximum height; a square pair and a fully unbounded pair count as portrait. `OrientationBuilder::new(builder)` passes `(orientation, root, commands)` and uses the legacy despawn-then-rebuild path. `OrientationBuilder::reusing(context, commands)` instead receives an `OrientationBuilderContext` containing `orientation`, `constraints`, `root`, `previous_children`, and `direction`, so children left alive keep focus, scroll, and text state across the flip. Both constructors have `from_arc` / `reusing_from_arc` variants.

The closure runs on the first frame and again only when the derived orientation flips, when the resolved direction changes, when the callback instance is replaced, or when `OrientationBuilderNode::force_rebuild()` is called. A resize that stays within the same orientation never respawns the subtree. Because this reads layout constraints, it describes the space the widget receives rather than a physical screen orientation; for sensor-style device orientation use `DeviceOrientationBuilder`. Incoming constraints are reconstructed through the same `PostLayout` path as `LayoutBuilder`, tightened by the root's own style and deflated by padding and border, with the one-pass rebuild lag after a layout change.

Direction is resolved per pass from the nearest runtime `UiDirectionality` ancestor, falling back to the spawn-captured direction, and is pushed around the closure so adaptively spawned descendants inherit it. `Styled` applies to the builder root, and the auto root sizes to the rebuilt children. The closure re-runs only on accepted flips, which keeps steady-state frames cheap.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-orientationbuilder" title="OrientationBuilder interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-orientationbuilder)

## Try it

Click **Flip stage size** to switch the stage between 300×110 (landscape) and 150×190 (portrait) and watch the rebuilt Orientation label and background color update. The demo has no drag-resize, rebuild counter, legacy/reusing toggle, or force-rebuild control.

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
