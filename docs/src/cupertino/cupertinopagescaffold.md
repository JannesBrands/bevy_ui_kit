# CupertinoPageScaffold

`CupertinoPageScaffold` is the iOS page container: it paints the theme's `scaffold_background_color` and optionally stacks a navigation bar over the page content following Flutter's `Stack` model. Build with `CupertinoPageScaffold::new()`, then `.navigation_bar(bar)` (accepts `CupertinoNavigationBar` or `CupertinoSliverNavigationBar`, which converts to its static large-title form), `.content("text")` or `.child(entity)`, `.background(CupertinoDynamicColor)`, `.overlay_navigation_bar(bool)` (default `true`), `.layout_in_flow(bool)` for the documented Bevy opt-out, and `.resize_to_avoid_bottom_inset(bool)` (default `true`). The root carries `CupertinoPageScaffoldMarker`, the body `CupertinoPageScaffoldContent`, and overlay wiring `CupertinoPageScaffoldOverlay { bar, content, opaque }`.

In overlay mode the bar is absolutely positioned and the content is padded by the bar's laid-out height only when the painted bar is fully opaque (alpha `0xFF`); a translucent bar lets content run underneath. A scaffold-owned bar is tinted through `automatic_background_visibility` and spawned with a no-text-scaling context. The scaffold's bottom inset follows the foundation `ViewInsets` resource when resizing is enabled, and the top safe area comes from the foundation safe-area inset. Hosts can emit `CupertinoStatusBarTap` on the scaffold to forward a scoped `ScrollToTop` message to primary scroll views in its subtree. There is no `MediaQuery` object here — the foundation resource and inset sync stand in for it. In the demo, toggle the navigation bar, opaque bar, overlay mode, keyboard resizing, 44 dp top safe area, and 120 dp bottom keyboard inset while watching the overlay padding, content bounds, and measured status.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinopagescaffold" title="CupertinoPageScaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinopagescaffold)

## Try it

Toggle Navigation bar and Opaque bar to compare the translucent bar, which lets content scroll underneath, with an opaque bar that pads the content by its height. Switch Overlay bar and Resize for keyboard, turn on Top safe area (44 dp) and Keyboard inset (120 dp), and watch the content bounds and status panel update. Scroll the preview list and press Emit status-bar tap to log CupertinoStatusBarTap and return the primary scroll view to the top.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::navigation::{CupertinoNavigationBar, CupertinoPageScaffold};

fn spawn_page(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    CupertinoPageScaffold::new()
        .navigation_bar(CupertinoNavigationBar::new("Scaffold").back_button(false))
        .content("Body content")
        .overlay_navigation_bar(true)
        .spawn(commands, parent, theme);
}
```
