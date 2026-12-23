# CupertinoNavigationBar

The iOS top navigation bar. It is 44 dp high and translucent. Use it at the top of a screen for a title and page actions.

## Usage

Create the bar with one of three constructors:

- `CupertinoNavigationBar::new("Settings")` gives a centred title and an implied back button.
- `CupertinoNavigationBar::large("Title")` gives the static large-title layout.
- `CupertinoNavigationBar::empty()` gives no titles. The title then derives from `.route_title(...)`.

Spawn it with `.spawn(commands, parent, theme)`. `spawn` returns the root entity.

`height_dp()` reports the total height. It is 44 dp plus any large-title, bottom, or search section.

## Options

| Method | Effect |
| --- | --- |
| `.leading(entity)` | Replace the leading slot. Wins over the implied back button. |
| `.trailing(entity)` | Append a trailing action entity. |
| `.back_button(bool)` | Show or hide the implied back button. |
| `.implies_leading(bool)` | Allow or block the implied back button. |
| `.leading_kind(CupertinoNavBarLeadingKind::{Back, Cancel, None})` | Set the implied leading affordance. |
| `.previous_page_title(...)` | Set the label next to the back chevron. |
| `.middle(...)` | Set or replace the centred middle title. |
| `.large_title(...)` | Add a large-title section below the bar. |
| `.background(...)` | Override the bar fill colour. |
| `.border(...)` | Override the hairline colour. |
| `.padding(UiRect)` | Override the toolbar row padding. |
| `.bottom(entity)` | Set the widget below the toolbar row. |
| `.bottom_height(dp)` | Declare the bottom slot height in dp. |
| `.bottom_mode(CupertinoNavBarBottomMode::{Automatic, Always})` | Set whether the bottom slot shrinks while scrolling. |
| `.always_show_middle(bool)` | Control whether the middle title stays visible over the large title. |
| `.search_field(CupertinoSearchTextField)` | Attach a search field to the bottom slot. |
| `.apply_safe_area(bool)` | Keep the bar clear of the top safe-area inset. |
| `.scroll_entity(view)` | Link the scroll view that drives the scroll-under fade. |

## Behaviour

### Layout and paint

- The bar paints the theme translucent `bar_background_color`.
- A 0.5 dp bottom hairline (`CupertinoNavBarHairline`) separates it from the content.
- The middle title is centred over the whole bar, independent of the leading and trailing slots.

### Scroll

- Under a `CupertinoPageScaffold`, `automatic_background_visibility` tints the bar to the scaffold background.
- Its own colours fade in when content scrolls under.
- Link a scroll view with `.scroll_entity(...)` to drive the fade and the large-title collapse.

### Back button

- The implied back or `Cancel` button emits `CupertinoBackRequested`.
- A containing navigator pops the route itself.

### Text scaling

- Standalone, toolbar text scale is clamped to `1.0..=1.235`.
- Under a scaffold, scaling is pinned.

## Accessibility

- The middle title carries heading semantics.

## Limitations

- The root carries a 10 dp `CupertinoNavBarBackdropBlur` and a foundation backdrop-filter spec.
- `bevy_ui` has no native backdrop pass to paint them. The translucent fill is the visible fallback.
- `stretch` is stored only. There is no sliver overscroll protocol to act on it.
- Bevy has no route stack. Pass `leading_kind` explicitly for route-aware leading affordances.

## Interactive demo

In the demo, pick a leading mode: `Back`, `Cancel`, `None`, or `Custom` (a bell icon button). Toggle the trailing Share and More icons and the search section (placeholder `Search settings`).

The status panel reports the leading mode, trailing and search state, and the measured bar height. The event log records `CupertinoBackRequested`, search activation and cancel, and custom, Share, or More activations.

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinonavigationbar" title="CupertinoNavigationBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinonavigationbar)

## Try it

- Pick `Back`, `Cancel`, `None`, or `Custom` to swap the leading affordance. Watch the bar rebuild and the status height update.
- Toggle Trailing slot and Search section to add or remove the Share and More icon buttons and the search field.
- Click the custom bell, `Share`, or `More` button to log an activation.
- Click the implied back or `Cancel` button to see `CupertinoBackRequested` in the event log.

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
