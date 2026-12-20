# MouseRegion

`MouseRegion` is the hover surface modeled on Flutter's `MouseRegion`. It spawns a layout node with callbacks `on_enter(Entity)`, `on_exit(Entity)`, and `on_hover(Entity, Vec2)`, stores live hover state in `MouseRegionState { hovered, position, cursor }`, and emits the entity events `MouseRegionEntered`, `MouseRegionExited`, and `MouseRegionHovered`. By default it is opaque (`opaque(true)`), blocking entities below it; `opaque(false)` maps to `HitTestBehavior::Translucent`, and `hit_test_behavior(...)` overrides the policy directly. Its initial cursor is `MouseCursor::Defer`, which lets an outer region's cursor win.

Set a cursor request with `.cursor(MouseCursor::click())` or another `SystemCursorIcon` converted through `MouseCursor`. The registered `sync_mouse_region_cursor_system` resolves hovered regions in front-to-back hit order, walks ancestors, and picks the first non-deferred cursor; when Bevy's `CursorIconPlugin` is active it stamps `EntityCursor` on the claiming entity so the plugin owns the window write, and otherwise it writes the window cursor itself and restores the default on exit. In the demo, move the pointer into, across, and out of the region to see its background change and the status line report entry with the pointing-hand cursor request, live pointer coordinates, and exit. `MouseRegion` paints and announces nothing on its own, so style the surface through `Styled` and add semantic roles or labels if the hover target conveys meaning. Keyboard-only users cannot trigger hover callbacks, so avoid making essential information hover-exclusive. Nested regions only clear hover on the region whose original `PointerOut` target left, preventing flicker when moving between children.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-mouseregion" title="MouseRegion interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-mouseregion)

## Try it

Move the pointer into and across the region, then leave it: the background switches color and the status line reports the pointing-hand cursor request, live pointer coordinates, and exit with the default cursor restored.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{
    Container, IntoUiElement, MouseCursor, MouseRegion, ParentElement, Styled, UiText,
};

fn spawn_hover_target(commands: &mut Commands, parent: Entity) {
    MouseRegion::new()
        .cursor(MouseCursor::click())
        .on_hover(|entity, position| info!("{entity:?} at {position:?}"))
        .child(
            Container::new()
                .padding(16.0)
                .bg(Color::srgb(0.22, 0.25, 0.32))
                .child(UiText::new("Hover target")),
        )
        .spawn_into(commands, Some(parent));
}
```
