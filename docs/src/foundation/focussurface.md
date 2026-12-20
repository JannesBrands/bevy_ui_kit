# FocusSurface

`FocusSurface` binds a string focus ID to an entity, mirroring Flutter's `Focus` widget at the entity-binding layer. Create it with `FocusSurface::new(id)` and chain options: `autofocus(bool)` takes focus on first sync only when the enclosing scope has no focused child (first autofocus wins); `skip_traversal(bool)` keeps the ID focusable while excluding it from Tab traversal; `tab_index(i32)` sets an explicit Bevy sequential index; `order_key(FocusOrderKey::numeric(f64) / lexical(...))` assigns an ordered-traversal key; `tab_group(order, modal)` marks a Bevy tab group for descendant surfaces; and `descendants_focusable`, `descendants_traversable`, `can_request_focus`, or `exclude_focus` control subtree focus behavior. The spawned entity receives `FocusId`, `FocusSurfaceState`, and a derived Bevy `TabIndex`.

The sync pass registers each surface in the `FocusScopeState` resource, records the ID-to-entity binding in `FocusEntityMap`, links nested surfaces, and mirrors focus bidirectionally with Bevy's `InputFocus` through `mirror_input_focus_system`. While Bevy's native tab engine is registered, the scope's effective traversal order is published as distinct `TabIndex` ranks on bound surfaces (explicit builder indices stay exempt), so ordinary Tab and Shift+Tab work once a `TabGroup` ancestor gathers them; headless or foundation-only hosts fall back to polling traversal. In the demo, Alpha autofocuses, Beta is marked `skip_traversal` so Tab skips it while clicking still focuses it, and Gamma is a normal traversable surface; press Tab or Shift+Tab or click a card to see the focused card highlight and status readout. Focus surfaces paint no focus ring, so style the focused state from your own theme and provide visible focus indicators for keyboard users. Runtime mutation supports changing the ID and flags, but autofocus never re-fires and clearing a previously set `order_key` is not supported.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-focussurface" title="FocusSurface interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-focussurface)

## Try it

Press Tab and Shift+Tab to move between Alpha and Gamma, noting that Beta is skipped by Tab, then click Beta to confirm a `skip_traversal` surface can still receive focus. Click any card to focus it and watch the card highlight and status line report which surface gained focus.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{
    Container, FocusOrderKey, FocusSurface, IntoUiElement, ParentElement, Styled, UiText,
};

fn spawn_focusables(commands: &mut Commands, parent: Entity) {
    FocusSurface::new("email")
        .autofocus(true)
        .order_key(FocusOrderKey::numeric(1.0))
        .child(UiText::new("Email"))
        .spawn_into(commands, Some(parent));

    FocusSurface::new("submit")
        .order_key(FocusOrderKey::numeric(2.0))
        .child(Container::new().padding(8.0).child(UiText::new("Submit")))
        .spawn_into(commands, Some(parent));
}
```
