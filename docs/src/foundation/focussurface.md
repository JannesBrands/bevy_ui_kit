# FocusSurface

`FocusSurface` binds a string focus ID to an entity. It mirrors Flutter's `Focus` widget at the entity-binding layer. Use it to make an entity focusable.

## Usage

Create it with `FocusSurface::new(id)`. The spawned entity receives `FocusId`, `FocusSurfaceState`, and a derived Bevy `TabIndex`.

## Options

| Method | Effect |
| --- | --- |
| `autofocus(bool)` | Takes focus on first sync. It does so only when the enclosing scope has no focused child. First autofocus wins. |
| `skip_traversal(bool)` | Keeps the ID focusable. It excludes the ID from Tab traversal. |
| `tab_index(i32)` | Sets an explicit Bevy sequential index. |
| `order_key(FocusOrderKey::numeric(f64) / lexical(...))` | Assigns an ordered-traversal key. |
| `tab_group(order, modal)` | Marks a Bevy tab group for descendant surfaces. |
| `descendants_focusable` | Controls subtree focus behaviour. |
| `descendants_traversable` | Controls subtree focus behaviour. |
| `can_request_focus` | Controls subtree focus behaviour. |
| `exclude_focus` | Controls subtree focus behaviour. |

## Behaviour

The sync pass registers each surface in the `FocusScopeState` resource. It records the ID-to-entity binding in `FocusEntityMap`. It links nested surfaces. It mirrors focus with Bevy's `InputFocus`, in both directions, through `mirror_input_focus_system`.
While Bevy's native tab engine is registered, the effective traversal order is published as distinct `TabIndex` ranks on bound surfaces. Explicit builder indices stay exempt. Ordinary Tab and Shift+Tab then work once a `TabGroup` ancestor gathers the surfaces.
- Headless or foundation-only hosts fall back to polling traversal.
- Runtime mutation supports changing the ID and flags.

In the demo, Alpha autofocuses. Beta uses `skip_traversal`, so Tab skips it. Clicking still focuses it. Gamma is a normal traversable surface. Press Tab or Shift+Tab, or click a card. The focused card highlights. The status readout updates.

## Accessibility

Focus surfaces paint no focus ring. Style the focused state from your own theme. Provide visible focus indicators for keyboard users.

## Limitations

- Autofocus never re-fires.
- Clearing a previously set `order_key` is not supported.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-focussurface" title="FocusSurface interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-focussurface)

## Try it

1. Press Tab and Shift+Tab. Move between Alpha and Gamma. Beta is skipped by Tab.
2. Click Beta. A `skip_traversal` surface can still receive focus.
3. Click any card to focus it. Watch the card highlight. The status line reports which surface gained focus.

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
