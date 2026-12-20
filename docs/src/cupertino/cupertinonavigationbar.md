# CupertinoNavigationBar

`CupertinoNavigationBar` is the 44 dp translucent iOS top bar. Create it with `CupertinoNavigationBar::new("Settings")` for a centred title, `CupertinoNavigationBar::large("Title")` for the static large-title layout, or `CupertinoNavigationBar::empty()` when the title derives from `.route_title(...)`. Slot and style builders include `.leading(entity)`, `.trailing(entity)`, `.back_button(bool)`, `.implies_leading(bool)`, `.leading_kind(CupertinoNavBarLeadingKind::{Back, Cancel, None})`, `.previous_page_title(...)`, `.middle(...)`, `.large_title(...)`, `.background(...)`, `.border(...)`, `.padding(UiRect)`, `.bottom(entity)`, `.bottom_height(dp)`, `.bottom_mode(CupertinoNavBarBottomMode::{Automatic, Always})`, `.always_show_middle(bool)`, `.search_field(CupertinoSearchTextField)`, `.apply_safe_area(bool)`, and `.scroll_entity(view)`. `spawn` returns the root entity, and `height_dp()` reports 44 dp plus any large-title, bottom, or search section.

The bar paints the theme's translucent `bar_background_color`, a 0.5 dp bottom hairline (`CupertinoNavBarHairline`), and stamps a 10 dp `CupertinoNavBarBackdropBlur` plus a foundation backdrop-filter spec; `bevy_ui` has no native backdrop pass, so the translucent fill is the visible fallback. Under a `CupertinoPageScaffold`, `automatic_background_visibility` tints the bar to the scaffold background and fades in its own colours when content scrolls under. The implied back or Cancel button emits `CupertinoBackRequested` (a containing navigator pops the route itself), toolbar text scaling is clamped to `1.0..=1.235` standalone and pinned under a scaffold, and the middle title carries heading semantics. `stretch` is stored only because no sliver overscroll protocol exists, and Bevy has no route stack, so pass `leading_kind` explicitly for route-aware leading affordances. In the demo, choose a leading mode from Back, Cancel, None, or Custom (a bell icon button), toggle the trailing Share and More icons, and enable the search section (placeholder `Search settings`). The status panel reports leading, trailing, search state, and the measured bar height, while the event log records `CupertinoBackRequested`, search activation/cancel, and custom, Share, or More activations.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinonavigationbar" title="CupertinoNavigationBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinonavigationbar)

## Try it

Pick Back, Cancel, None, or Custom to swap the leading affordance and watch the bar rebuild and the status height update. Toggle Trailing slot and Search section to add or remove the Share/More icon buttons and the search field, and click the custom bell, Share, or More buttons to log activations. Click the implied Back or Cancel button to see CupertinoBackRequested in the event log.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::navigation::CupertinoNavigationBar;

fn spawn_bar(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    CupertinoNavigationBar::new("Settings")
        .back_button(true)
        .previous_page_title("Home")
        .apply_safe_area(true)
        .spawn(commands, parent, theme);
}
```
