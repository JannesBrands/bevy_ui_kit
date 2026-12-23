# Md3TabBarView

`Md3TabBarView` is the page pager paired with `Md3Tabs`. It mirrors Flutter's `TabBarView`. It uses a horizontal scroll view with page snapping.

## Usage

Spawn your pages as entities first. Pass them to `Md3TabBarView::new(vec![page_a, page_b, page_c])`. Then call `.spawn(parent, theme)`.

Spawning reparents each page under an `Md3TabBarViewPage` slot. The slot carries `TabPanel` semantics.

## Options

| Method | Effect |
| --- | --- |
| `.link_tabs(tabs_entity)` | Link the pager to a tab strip. |
| `.viewport_fraction(1.0)` | Set the fraction of the viewport each page takes. Default is `1.0`. |
| `.page_width_dp(dp)` | Pin an explicit page width in dp. |
| `.physics(ScrollPhysics)` | Set the scroll physics. Default is `ScrollPhysics::Clamping`. |

## Behaviour

Pages keep their own host-owned content and layout. The slot provides width and full-height constraints.

When linked, the pager and strip stay in sync both ways. Selecting a tab animates the pager to that page over `300 ms` with `Curves.ease`. Changing the strip's fractional value does the same.

Swiping the pager writes `Md3TabsState::fractional_value` as you move. The indicator tracks the gesture. The pager then selects the settled page.

Internal warp and scroll guards prevent feedback loops. Initial positioning waits until layout provides a page extent. With Reduced Motion, the pager jumps directly to the selected page.

`Md3TabBarViewState` exposes the linked tabs entity, page count, viewport fraction, and optional explicit page width.

## Accessibility

Each `Md3TabBarViewPage` slot carries `TabPanel` semantics.

## Limitations

- The page count must match the linked `Md3TabsState` count. A debug assertion enforces this once both are visible.
- The pager takes ownership of page entities under its slots.
- There is no navigator or lazy page recycling. Spawn all pages up front.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3tabbarview" title="Md3TabBarView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3tabbarview)

## Try it

1. Click the **Overview**, **Details**, or **Activity** tabs to page the linked view.
2. Swipe or drag between pages. See the tab indicator follow and settle.
3. Use **Previous page** and **Next page** to change the selection from code.
4. Read `TabBarView: selected index N` or `Page selected: N` in the status pill.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::{Md3TabBarView, Md3Tabs};
use bevy_ui_material::Md3Theme;

fn spawn_tabs_and_pager(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    let tabs = Md3Tabs::new(["Overview", "Tokens", "Widgets"]).spawn(parent, theme);
    let first = parent.spawn(Text::new("Overview page")).id();
    let second = parent.spawn(Text::new("Tokens page")).id();
    let third = parent.spawn(Text::new("Widgets page")).id();
    Md3TabBarView::new(vec![first, second, third])
        .link_tabs(tabs)
        .spawn(parent, theme);
}
```
