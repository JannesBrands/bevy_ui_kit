# CupertinoSliverRefreshControl

`CupertinoSliverRefreshControl` is the builder for iOS pull-to-refresh. Pull down at the top of a list to trigger a refresh. The control shows an activity indicator while the refresh runs.

## Usage

Create the control with `CupertinoSliverRefreshControl::new()`. The defaults are a `100` dp trigger distance, a `60` dp indicator extent, and a `14` dp radius.

First spawn the foundation scroll view. Pass its entity to `.scroll_entity(view)`. `.bind_scroll(view)` is an alias for the same binding.

Then spawn the control under that same view. Its top edge aligns with the viewport. Use `ScrollPhysics::Bouncing` on the view. Clamping views can never arm the refresh. See Limitations.

## Options

| Method | Effect |
|---|---|
| `trigger_distance(dp)` | Sets the trigger distance. Asserted positive. Default `100` dp. |
| `indicator_extent(dp)` | Sets the indicator extent. Default `60` dp. |
| `radius(dp)` | Sets the radius. Default `14` dp. |
| `scroll_entity(view)` | Binds the control to a scroll view. |
| `bind_scroll(view)` | Alias for `scroll_entity(view)`. |
| `state()` | Returns the configured state. |
| `linked_scroll_entity()` | Reads the current scroll view binding. |

## Behaviour

### Layout

`bevy_ui` has no sliver protocol. The control is an absolutely positioned overlay pinned to its parent's top edge. It is not an in-flow sliver. It never pushes content down. Its height follows the state's `indicator_height()`.

### Bound behaviour

While bound, the view's leading overscroll feeds `CupertinoRefreshControlState::pull`. At drag end, the drag-end edge calls `release`.

`step_cupertino_refresh_controls_system` drives the child `CupertinoActivityIndicator`. On each threshold crossing it emits `CupertinoRefreshTriggered`. It also requests a medium haptic through `CupertinoHapticRequested`. This happens once per threshold crossing.

### Unbound behaviour and direct control

Unbound controls keep a deprecated subtree-drag fallback. Hosts can also drive `pull`, `release`, and `complete` directly on the state.

Reduced Motion snaps retraction.

### Demo

Choose the `Default`, `Compact`, or `Tall` preset. Trigger distances are `100`/`64`/`128` dp. Extents are `60`/`44`/`72` dp. Radii are `14`/`11`/`16` dp.

Drag the custom bouncing scroll view down. Watch the pull extent, threshold crossing, refresh hold, and retract. The `Phase` readout tracks pull progress. The trigger log counts crossings.

## Limitations

- The control is an overlay. It has no sliver layout participation.
- It has no built-in semantics of its own.
- Clamping views never produce leading overscroll. They can never arm the refresh.
- Without a binding, only the deprecated subtree-drag fallback remains.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinosliverrefreshcontrol" title="CupertinoSliverRefreshControl interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinosliverrefreshcontrol)

## Try it

- Choose `Default`, `Compact`, or `Tall` in the preset control. Trigger distances are `100`/`64`/`128` dp. Extents are `60`/`44`/`72` dp. Radii are `14`/`11`/`16` dp.
- Drag the `Bound bouncing scroll view · 24 rows` downward from the top.
- Release short of the preset trigger distance to see the indicator retract.
- Pull past the trigger distance to fire a refresh and enter the hold.
- During the hold, press `Complete Refresh` or wait `1.6` s for auto-completion. The `Phase` readout tracks pulled distance, progress, and armed state. The log counts triggers.
- Changing the preset rebuilds the list and control.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::{ScrollAxis, ScrollPhysics, ScrollView};
use bevy_ui_cupertino::CupertinoThemeData;
use bevy_ui_cupertino::components::feedback::{
    CupertinoRefreshControlState, CupertinoRefreshTriggered, CupertinoSliverRefreshControl,
};

fn spawn_refreshable(
    mut commands: Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
) {
    let list = ScrollView::new(ScrollAxis::Vertical)
        .physics(ScrollPhysics::Bouncing)
        .always_scrollable(true)
        .show_scrollbar(false)
        .spawn_into(&mut commands, Some(parent));

    let control = CupertinoSliverRefreshControl::new()
        .trigger_distance(100.0)
        .indicator_extent(60.0)
        .scroll_entity(list)
        .spawn(&mut commands, list, theme);

    commands.entity(control).observe(
        |trigger: On<CupertinoRefreshTriggered>,
         mut states: Query<&mut CupertinoRefreshControlState>| {
            if let Ok(mut state) = states.get_mut(trigger.entity) {
                state.release();
                state.complete();
            }
        },
    );
}
```
