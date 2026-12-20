# Md3NavigationDrawer

`Md3NavigationDrawer` is the Material Design 3 navigation drawer. Create it with `Md3NavigationDrawer::new(vec![Md3NavigationDestination::new(id, label, icon), ...])`, which defaults to an open standard drawer 304 dp wide on `surfaceContainerLow` with a `secondaryContainer` indicator, level-0 elevation, and a 20 dp closed edge-drag strip. Configure `.variant(Md3NavigationDrawerVariant::{Standard, Modal})`, `.open(bool)`, `.selected_index(...)`, `.header(entity)`, `.child(entity)`, `.footer(entity)`, `.entries(Vec<Md3DrawerEntry>)`, `.placement(Md3NavigationDrawerPlacement::{Start, End})`, `.width_dp(dp)`, `.elevation(level)`, `.indicator(token)`, `.background(token)`, `.barrier_dismissible(bool)`, `.scrim_alpha(alpha)`, `.edge_drag_width_dp(dp)`, `.enable_open_drag_gesture(bool)`, `.reveal_mode(Md3NavigationDrawerRevealMode::{WidthFactor, Translation, Squeeze})`, or `.theme_data(...)`.

`entries` interleaves `Md3DrawerEntry::{Destination, Divider, Custom}` items in order; selection indexes count destination entries only. `Md3NavigationState` tracks `selected_index`, count, and `drawer_open`. Activating a destination selects it, repaints siblings, mirrors accessibility selection, and emits `Md3SelectionChanged`; modal scrim activation closes the drawer with `Md3Dismissed`, and dragging from the edge strip opens it when the gesture is enabled. `reveal_mode` controls how the panel grows or slides from its docked edge.

The drawer exposes a labelled `Navigation` role for standard mode and `Dialog` while a modal drawer is open; the modal scrim blocks pointer input. Known limitations: desktop hosts receive no automatic platform gate for edge drag and should pass `enable_open_drag_gesture(false)` to opt out; selecting a destination does not automatically close a modal drawer; `Squeeze` scales painted content rather than re-laying it out; and modal scrim defaults to alpha `0.54`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3navigationdrawer" title="Md3NavigationDrawer interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3navigationdrawer)

## Try it

Compare the open Standard drawer with its five destinations and the initially closed Modal drawer with its divider entry, badge, and disabled Help destination; select destinations to read the drawer name and selected index, use Toggle modal drawer to open or close the modal drawer, and dismiss it with the scrim to see the dismissal reason.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::{
    Md3NavigationDestination, Md3NavigationDrawer, Md3NavigationDrawerVariant,
};
use bevy_ui_material::{Md3IconId, Md3Theme};

fn spawn_drawer(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3NavigationDrawer::new(vec![
        Md3NavigationDestination::new(0, "Documents", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday),
        Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
    ])
    .variant(Md3NavigationDrawerVariant::Standard)
    .selected_index(1)
    .spawn(parent, theme);
}
```
