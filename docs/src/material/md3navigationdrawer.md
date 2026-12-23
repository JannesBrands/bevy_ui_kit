# Md3NavigationDrawer

`Md3NavigationDrawer` is the Material Design 3 navigation drawer. Use it for side navigation destinations in a panel.

## Usage

Create it with `Md3NavigationDrawer::new(vec![Md3NavigationDestination::new(id, label, icon), ...])`. Configure it, then call `.spawn(parent, theme)`.

By default it is an open standard drawer. It is `304 dp` wide on `surfaceContainerLow`. Its indicator is `secondaryContainer`. Its elevation is level `0`. Its closed edge-drag strip is `20 dp` wide.

## Options

| Method | Effect |
| --- | --- |
| `.variant(Md3NavigationDrawerVariant::Standard)` | Uses a standard drawer. |
| `.variant(Md3NavigationDrawerVariant::Modal)` | Uses a modal drawer. |
| `.open(bool)` | Sets the initial open state. |
| `.selected_index(...)` | Sets the selected index. |
| `.header(entity)` | Sets the header content. |
| `.child(entity)` | Sets the child content. |
| `.footer(entity)` | Sets the footer content. |
| `.entries(Vec<Md3DrawerEntry>)` | Sets the entries in order. |
| `.placement(Md3NavigationDrawerPlacement::Start)` | Docks the drawer at the start edge. |
| `.placement(Md3NavigationDrawerPlacement::End)` | Docks the drawer at the end edge. |
| `.width_dp(dp)` | Sets the width. |
| `.elevation(level)` | Sets the elevation level. |
| `.indicator(token)` | Sets the indicator token. |
| `.background(token)` | Sets the background token. |
| `.barrier_dismissible(bool)` | Sets whether the barrier dismisses the drawer. |
| `.scrim_alpha(alpha)` | Sets the scrim alpha. The modal default is `0.54`. |
| `.edge_drag_width_dp(dp)` | Sets the edge-drag strip width. |
| `.enable_open_drag_gesture(bool)` | Enables or disables the edge-drag open gesture. |
| `.reveal_mode(Md3NavigationDrawerRevealMode::WidthFactor)` | Controls how the panel grows from its docked edge. |
| `.reveal_mode(Md3NavigationDrawerRevealMode::Translation)` | Controls how the panel slides from its docked edge. |
| `.reveal_mode(Md3NavigationDrawerRevealMode::Squeeze)` | Scales the painted content. It does not re-lay it out. |
| `.theme_data(...)` | Overrides theming for this drawer. |

## Behaviour

- `entries` interleaves `Md3DrawerEntry::Destination`, `Md3DrawerEntry::Divider`, and `Md3DrawerEntry::Custom` items in order.
- Selection indexes count destination entries only.
- `Md3NavigationState` tracks `selected_index`, count, and `drawer_open`.
- Activating a destination selects it. It repaints siblings. It mirrors accessibility selection. It emits `Md3SelectionChanged`.
- Modal scrim activation closes the drawer. It emits `Md3Dismissed`.
- Dragging from the edge strip opens the drawer, when the gesture is enabled.
- `reveal_mode` controls how the panel grows or slides from its docked edge.
- The demo shows an open `Standard` drawer with five destinations. It also shows an initially closed `Modal` drawer with a divider entry, a badge, and a disabled `Help` destination.
- Select destinations to read the drawer name and selected index. Use `Toggle modal drawer` to open or close the modal drawer. Dismiss it with the scrim to see the dismissal reason.

## Accessibility

- The drawer exposes a labelled `Navigation` role in standard mode.
- It exposes a `Dialog` role while a modal drawer is open.
- Activation mirrors accessibility selection.
- The modal scrim blocks pointer input.

## Limitations

- Desktop hosts get no automatic platform gate for edge drag. Pass `enable_open_drag_gesture(false)` to opt out.
- Selecting a destination does not automatically close a modal drawer.
- `Squeeze` scales painted content rather than re-laying it out.
- Modal scrim defaults to alpha `0.54`.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3navigationdrawer" title="Md3NavigationDrawer interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3navigationdrawer)

## Try it

- Compare the open `Standard` drawer with its five destinations and the initially closed `Modal` drawer.
- Select destinations. Read the drawer name and selected index.
- Use `Toggle modal drawer` to open or close the modal drawer.
- Dismiss the modal drawer with the scrim. See the dismissal reason.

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
