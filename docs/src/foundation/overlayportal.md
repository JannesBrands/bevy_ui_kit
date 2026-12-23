# OverlayPortal

`OverlayPortal` is a top-layer portal. It is modelled on Flutter's `OverlayPortal` and overlay routes. Use it for menus and similar floating panels.

## Usage

Build it with `OverlayPortalBuilder::new()`. This spawns a portal root. The root also acts as a scrim when open.

The builder stores the `OverlayPortal` component. It also registers a scrim-click observer.

Drive visibility through the `OverlayPortal` component, with `show`, `hide`, `set_open`, and `toggle`. Use `OverlayPortalController` when you work with explicit positions.

## Options

Defaults are `open: true`, `dismiss_on_scrim: true`, and `dismiss_on_escape: true`. Also `maintain_state: false`, and no anchor.

| Method | Effect |
| --- | --- |
| `.anchor(entity)` | Anchors the portal to an entity. |
| `.anchor_below()` | Places it below the anchor. |
| `.anchor_placement(OverlayAnchorPlacement::new().side(AnchorSide::Below).align(AnchorAlign::Start))` | Sets the placement. |
| `.open(false)` | Starts hidden. |
| `.open_at(point)` | Opens at an explicit top-left point. |
| `.dismiss_on_scrim(false)` | Does not close on a scrim click. |
| `.dismiss_on_escape(false)` | Does not close on Escape. |
| `.box_shadow(...)` | Configures the shadow. |
| `.flip_to_fit(margin)` | Configures flipping to fit. |
| `.menu_placement(overlay_padding, attachment_offset)` | Configures menu placement. |
| `.separate_overlay_child(true)` | Mounts content in a separate child. |
| `.overlay_child_builder(...)` | Builds that separate child. |

## Behaviour

- The `sync_overlay_portals_system` applies the open state. It switches the root between `Display::Flex` and `Display::None`, without despawning it.
- A separate overlay child is discarded on hide, unless `maintain_state(true)` is set.
- Escape closes only the topmost eligible open portal in the focused entity's ancestor chain. If nothing is focused, it closes the topmost fallback candidate.
- Scrim clicks close the clicked portal, unless dismissal is guarded.
- Positioning uses Bevy's popover delegation when the portal is a child of its anchor.

## Accessibility

The panel adds no focus trap and no semantics by itself. Style it with theme surface colors. Give menu items roles, and return focus deliberately.

## Limitations

- Without popover delegation, positioning falls back to foundation math. This uses a previous-frame layout contract.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-overlayportal" title="OverlayPortal interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-overlayportal)

## Try it

- Click Open menu to toggle the portal. Watch the menu appear below the anchor.
- Pick Item A or Item B to close it. See the selection reported.
- Press Escape, or click the panel, to close it. The portal root acts as the scrim. Watch the status line update.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{
    Container, GestureActivated, GestureDetector, IntoUiElement, OverlayPortal,
    OverlayPortalBuilder, ParentElement, Styled, UiText,
};

fn spawn_menu(commands: &mut Commands, parent: Entity) {
    let anchor = GestureDetector::new()
        .padding(12.0)
        .bg(Color::srgb(0.3, 0.45, 0.8))
        .child(UiText::new("Open menu"))
        .spawn_into(commands, Some(parent));

    let portal = OverlayPortalBuilder::new()
        .open(false)
        .anchor(anchor)
        .anchor_below()
        .child(
            Container::new()
                .padding(12.0)
                .bg(Color::srgb(0.16, 0.17, 0.21))
                .child(UiText::new("Portal content")),
        )
        .spawn_into(commands, Some(parent));

    commands.entity(anchor).observe(
        move |_: On<GestureActivated>, mut portals: Query<&mut OverlayPortal>| {
            if let Ok(mut portal) = portals.get_mut(portal) {
                portal.toggle();
            }
        },
    );
}
```
