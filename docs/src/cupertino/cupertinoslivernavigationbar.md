# CupertinoSliverNavigationBar

`CupertinoSliverNavigationBar` is the large-title variant of the iOS navigation bar. `CupertinoSliverNavigationBar::new("Inbox")` lays out the standard 44 dp toolbar row plus a 52 dp large-title section (96 dp total) with the large title aligned to the 16 dp start padding. It mirrors the `CupertinoNavigationBar` builder surface — `.leading(entity)`, `.trailing(entity)`, `.back_button(bool)`, `.previous_page_title(...)`, `.middle(...)`, `.background(...)`, `.border(...)`, `.bottom(entity)`, `.padding(...)`, `.leading_kind(...)`, `.automatic_background_visibility(bool)`, `.enable_background_filter_blur(bool)`, `.bottom_height(dp)`, `.bottom_mode(...)`, `.always_show_middle(bool)`, `.route_title(...)`, `.automatically_imply_title(bool)`, `.apply_safe_area(bool)`, and `.scroll_entity(view)` — plus `search(large_title, CupertinoSearchTextField)` and `.search_field(...)` for the searchable morph.

The key known limitation is that `bevy_ui` has no sliver protocol: the default render is a static header rather than a collapsing `SliverPersistentHeader` that shrinks and pins inside a `CustomScrollView`. `.collapsed()` selects the 44 dp presentation explicitly (as in landscape or a fully scrolled page), moving the large title into the middle slot. When linked to a foundation scroll view with `.scroll_entity(...)`, the scroll-link system can animate the background and border fade, large-title transfer, bottom shrink, and search morph as an approximation, but the header remains a regular layout node. The large title uses the damped scale factor and carries heading semantics; backdrop blur is stamped as a spec because `bevy_ui` has no backdrop pass. In the demo, scroll the message list under the expanded, scroll-linked header, compare it with the collapsed 44 dp header, and tap the searchable header's search field to collapse the toolbar and slide in Cancel. The status panel reports the expanded, collapsed, and search heights and logs profile/compose/account/new-message activations plus `CupertinoNavBarSearchToggled`.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoslivernavigationbar" title="CupertinoSliverNavigationBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoslivernavigationbar)

## Try it

Scroll the expanded header's message list to watch the large title transfer and the background/hairline fade, and click its person or plus icon buttons to log Profile or Compose activations. Compare the static collapsed 44 dp header, then in the searchable header tap the Search messages field to collapse the bar and reveal Cancel; tap Cancel to reverse the morph and emit CupertinoNavBarSearchToggled.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::navigation::CupertinoSliverNavigationBar;

fn spawn_large_bar(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    CupertinoSliverNavigationBar::new("Inbox")
        .back_button(false)
        .collapsed()
        .spawn(commands, parent, theme);
}
```
