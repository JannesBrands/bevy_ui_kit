# Md3TabBarView

`Md3TabBarView` is the page pager paired with `Md3Tabs`, mirroring Flutter's `TabBarView`. It is built from a horizontal foundation scroll view with page snapping: spawn pages as entities first, pass them to `Md3TabBarView::new(vec![page_a, page_b, page_c])`, optionally chain `.link_tabs(tabs_entity)`, `.viewport_fraction(1.0)`, `.page_width_dp(dp)`, or `.physics(ScrollPhysics)`, and call `.spawn(parent, theme)`. Spawning reparents each page under an `Md3TabBarViewPage` slot that carries `TabPanel` semantics.

When linked, the pager and strip stay synchronised in both directions. Selecting a tab or changing its fractional value animates the pager to that page over 300 ms with `Curves.ease`; swiping the pager writes `Md3TabsState::fractional_value` continuously so the indicator tracks the gesture, then selects the settled page. Internal warp and scroll guards prevent feedback loops, and initial positioning is deferred until layout provides a page extent. Reduced Motion jumps directly to the selected page. `Md3TabBarViewState` exposes the linked tabs entity, page count, viewport fraction, and optional explicit page width.

Pages keep their own host-owned content and layout while the slot provides width and full-height constraints. The default `viewport_fraction` is `1.0` and `physics` is `ScrollPhysics::Clamping`. Known limitations: the page count must match the linked `Md3TabsState` count (a debug assertion enforces this once both are visible), the pager takes ownership of page entities under its slots, and the widget has no navigator or lazy page recycling — all pages are spawned up front.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3tabbarview" title="Md3TabBarView interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3tabbarview)

## Try it

Click the Overview, Details, or Activity tabs to page the linked view, swipe or drag between pages to see the tab indicator follow and settle, and use Previous page and Next page to change selection programmatically; read `TabBarView: selected index N` or `Page selected: N` in the status pill.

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
