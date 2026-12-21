# OverlayPortal

`OverlayPortal` is the top-layer portal modeled on Flutter's `OverlayPortal` and overlay routes. Build it with `OverlayPortalBuilder::new()`, which spawns a portal root that also acts as a scrim when open, stores the `OverlayPortal` component, and registers a scrim-click observer. Defaults are `open: true`, `dismiss_on_scrim: true`, `dismiss_on_escape: true`, `maintain_state: false`, and no anchor. Anchor it with `.anchor(entity)` plus `.anchor_below()` or `.anchor_placement(OverlayAnchorPlacement::new().side(AnchorSide::Below).align(AnchorAlign::Start))`; `.open(false)` starts hidden, `.open_at(point)` opens at an explicit top-left, `.dismiss_on_scrim(false)` and `.dismiss_on_escape(false)` alter dismissal, and `.box_shadow(...)`, `.flip_to_fit(margin)`, and `.menu_placement(overlay_padding, attachment_offset)` configure placement.

Drive visibility through the `OverlayPortal` component (`show`, `hide`, `set_open`, `toggle`) or `OverlayPortalController` when using explicit positions; `sync_overlay_portals_system` applies open state by switching the root between `Display::Flex` and `Display::None` without despawning it. Escape closes only the topmost eligible open portal in the focused entity's ancestor chain, or the topmost fallback candidate when nothing is focused; scrim clicks close the clicked portal unless guarded. For separate mount state, `.separate_overlay_child(true)` plus `.overlay_child_builder(...)` mounts content in a child that is discarded on hide unless `maintain_state(true)`. In the demo, click Open menu to open or close the anchored menu, choose Item A or Item B to close it and report the selection, or click the panel (the portal root itself acts as the scrim) or press Escape to dismiss it. The panel adds no focus trap or semantics by itself: style it with theme surface colors, give menu items roles, and return focus deliberately. Positioning uses Bevy's popover delegation when the portal is a child of its anchor, and otherwise falls back to foundation math with a previous-frame layout contract.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-overlayportal" title="OverlayPortal interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-overlayportal)

## Try it

Click Open menu to toggle the portal and watch the menu appear below the anchor. Pick Item A or Item B to close it and see the selection reported, or press Escape or click the panel (the portal root acts as the scrim) to close it and watch the status line update.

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
