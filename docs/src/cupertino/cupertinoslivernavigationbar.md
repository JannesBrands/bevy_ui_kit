# CupertinoSliverNavigationBar

`CupertinoSliverNavigationBar` is the large-title variant of the iOS navigation bar. Use it when a page needs a large title above the standard toolbar.

## Usage

Create the bar with `CupertinoSliverNavigationBar::new("Inbox")`, then call `spawn(commands, parent, theme)`.

The default layout has two parts. The standard toolbar row is `44` dp tall. The large-title section below it is `52` dp tall. The total height is `96` dp. The large title aligns to the `16` dp start padding.

Call `.collapsed()` to select the `44` dp presentation explicitly. You use the collapsed form in landscape or on a fully scrolled page. Collapsing moves the large title into the middle slot.

## Options

These builders mirror the `CupertinoNavigationBar` builder surface.

| Method | Effect |
|---|---|
| `leading(entity)` | Sets the leading entity. |
| `trailing(entity)` | Sets the trailing entity. |
| `back_button(bool)` | Shows or hides the back button. |
| `previous_page_title(...)` | Sets the previous page title. |
| `middle(...)` | Sets the middle content. |
| `background(...)` | Sets the background. |
| `border(...)` | Sets the border. |
| `bottom(entity)` | Sets the bottom entity. |
| `padding(...)` | Sets the padding. |
| `leading_kind(...)` | Sets the leading kind. |
| `automatic_background_visibility(bool)` | Controls automatic background visibility. |
| `enable_background_filter_blur(bool)` | Controls background filter blur. |
| `bottom_height(dp)` | Sets the bottom height. |
| `bottom_mode(...)` | Sets the bottom mode. |
| `always_show_middle(bool)` | Controls whether the middle is always shown. |
| `route_title(...)` | Sets the route title. |
| `automatically_imply_title(bool)` | Controls automatic title implication. |
| `apply_safe_area(bool)` | Controls safe-area application. |
| `scroll_entity(view)` | Links the bar to a scroll view. |
| `collapsed()` | Selects the `44` dp presentation. Moves the large title to the middle slot. |
| `search(large_title, CupertinoSearchTextField)` | Adds the searchable morph. |
| `search_field(...)` | Sets the search field for the searchable morph. |

## Behaviour

### Scroll linking

Link the bar to a foundation scroll view with `.scroll_entity(...)`. The scroll-link system can then animate several effects as an approximation:

- Background and border fade.
- Large-title transfer.
- Bottom shrink.
- Search morph.

The large title uses the damped scale factor. Backdrop blur is stamped as a spec. See Limitations for why.

### Demo

In the demo, scroll the message list under the expanded, scroll-linked header. Compare it with the collapsed `44` dp header. Tap the searchable header's search field. The toolbar collapses and `Cancel` slides in.

The status panel reports the expanded, collapsed, and search heights. It logs profile, compose, account, and new-message activations. It also logs `CupertinoNavBarSearchToggled`.

## Accessibility

The large title carries heading semantics.

## Limitations

- `bevy_ui` has no sliver protocol. The default render is a static header. It is not a collapsing `SliverPersistentHeader` that shrinks and pins inside a `CustomScrollView`.
- Even when linked to a scroll view, the header remains a regular layout node.
- Backdrop blur is stamped as a spec because `bevy_ui` has no backdrop pass.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinoslivernavigationbar" title="CupertinoSliverNavigationBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinoslivernavigationbar)

## Try it

- Scroll the expanded header's message list. Watch the large title transfer and the background and hairline fade.
- Click its person or plus icon buttons to log `Profile` or `Compose` activations.
- Compare the static collapsed `44` dp header.
- In the searchable header, tap the `Search messages` field to collapse the bar and reveal `Cancel`.
- Tap `Cancel` to reverse the morph and emit `CupertinoNavBarSearchToggled`.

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
