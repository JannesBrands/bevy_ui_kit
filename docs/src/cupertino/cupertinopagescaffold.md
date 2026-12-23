# CupertinoPageScaffold

`CupertinoPageScaffold` is the iOS page container.

It paints the theme's `scaffold_background_color`. It can stack a navigation bar over the page content. This follows Flutter's `Stack` model.

## Usage

Build it with `CupertinoPageScaffold::new()`.

Call `.spawn(commands, parent, theme)` to spawn it.

- The root carries `CupertinoPageScaffoldMarker`.
- The body carries `CupertinoPageScaffoldContent`.
- Overlay wiring is `CupertinoPageScaffoldOverlay { bar, content, opaque }`.

## Options

| Method | Effect |
| --- | --- |
| `.navigation_bar(bar)` | Set the navigation bar. It accepts `CupertinoNavigationBar` or `CupertinoSliverNavigationBar`. A sliver bar converts to its static large-title form. |
| `.content("text")` | Set text content. Or use `.child(entity)`. |
| `.child(entity)` | Set entity content. |
| `.background(CupertinoDynamicColor)` | Set the background colour. |
| `.overlay_navigation_bar(bool)` | Overlay the bar. Default is `true`. |
| `.layout_in_flow(bool)` | Use the documented Bevy opt-out for layout in flow. |
| `.resize_to_avoid_bottom_inset(bool)` | Resize for the bottom inset. Default is `true`. |

## Behaviour

### Layout

- In overlay mode, the bar is absolutely positioned.
- Content is padded by the bar's laid-out height only when the painted bar is fully opaque. Fully opaque means alpha `0xFF`.
- A translucent bar lets content run underneath.
- The bottom inset follows the foundation `ViewInsets` resource when resizing is enabled.
- The top safe area comes from the foundation safe-area inset.

### Navigation bar

- A scaffold-owned bar is tinted through `automatic_background_visibility`.
- It is spawned with a no-text-scaling context.

### Interaction

Hosts can emit `CupertinoStatusBarTap` on the scaffold. It forwards a scoped `ScrollToTop` message to primary scroll views in its subtree.

## Limitations

- There is no `MediaQuery` object here. The foundation resource and inset sync stand in for it.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinopagescaffold" title="CupertinoPageScaffold interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinopagescaffold)

## Try it

- Toggle `Navigation bar` and `Opaque bar`. Compare the translucent bar, which lets content scroll underneath, with an opaque bar that pads the content by its height.
- Switch `Overlay bar` and `Resize for keyboard`.
- Turn on `Top safe area (44 dp)` and `Keyboard inset (120 dp)`. Watch the content bounds and status panel update.
- Scroll the preview list. Press `Emit status-bar tap` to log `CupertinoStatusBarTap`. The primary scroll view returns to the top.
- In the demo, toggle the navigation bar, opaque bar, overlay mode, keyboard resizing, `44 dp` top safe area, and `120 dp` bottom keyboard inset. Watch the overlay padding, content bounds, and measured status.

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
