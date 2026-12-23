# MouseRegion

`MouseRegion` is a hover surface, modelled on Flutter's `MouseRegion`. Use it to react when the pointer enters, moves over, or leaves an area.

## Usage

Start with `MouseRegion::new()`. Add your content with `child(...)`, and spawn it as usual.

It spawns a layout node. It stores live hover state in `MouseRegionState { hovered, position, cursor }`.

It also emits entity events: `MouseRegionEntered`, `MouseRegionExited`, and `MouseRegionHovered`.

## Options

| Method | Effect |
| --- | --- |
| `.on_enter(Entity)` | Runs when the pointer enters. |
| `.on_exit(Entity)` | Runs when the pointer leaves. |
| `.on_hover(Entity, Vec2)` | Runs while the pointer moves over the region. |
| `.cursor(...)` | Sets the cursor request, for example `.cursor(MouseCursor::click())`. |
| `.opaque(bool)` | Defaults to `true`. The region blocks entities below it. |
| `.hit_test_behavior(...)` | Sets the hit-test policy directly. |

By default, `opaque(true)` applies. `opaque(false)` maps to `HitTestBehavior::Translucent`.

The initial cursor is `MouseCursor::Defer`. This lets an outer region's cursor win. You can also convert another `SystemCursorIcon` through `MouseCursor`.

## Behaviour

- The `sync_mouse_region_cursor_system` resolves hovered regions in front-to-back hit order.
- It walks up the ancestors and picks the first cursor that is not deferred.
- If Bevy's `CursorIconPlugin` is active, it stamps `EntityCursor` on the claiming entity. The plugin then owns the window write.
- Otherwise, it writes the window cursor itself. On exit, it restores the default cursor.
- Nested regions clear hover only on the region whose original `PointerOut` target left. This stops flicker when you move between children.

## Accessibility

`MouseRegion` paints nothing and announces nothing on its own. Style the surface through `Styled`. Add semantic roles or labels if the hover target conveys meaning.

Keyboard-only users cannot trigger hover callbacks. Do not make essential information available only on hover.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-mouseregion" title="MouseRegion interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-mouseregion)

## Try it

- Move the pointer into and across the region. The background switches color.
- Watch the status line report the pointing-hand cursor request and the live pointer coordinates.
- Move the pointer out. The status line reports the exit, and the default cursor is restored.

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
