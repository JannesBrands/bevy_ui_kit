# CupertinoSliverRefreshControl

`CupertinoSliverRefreshControl` is the builder for iOS pull-to-refresh. Because `bevy_ui` has no sliver protocol, it is implemented as an absolutely positioned overlay pinned to its parent's top edge rather than an in-flow sliver: it never pushes content down, and its height follows the state's `indicator_height()`. `CupertinoSliverRefreshControl::new()` uses a 100 dp trigger distance, 60 dp indicator extent, and 14 dp radius; customize with `.trigger_distance(dp)` (asserted positive), `.indicator_extent(dp)`, and `.radius(dp)`. Bind it to a foundation scroll view by spawning the view first and passing its entity to `.scroll_entity(view)` (alias `.bind_scroll(view)`), then spawn the control under that same view so its top edge aligns with the viewport. Use `ScrollPhysics::Bouncing`: clamping views never produce leading overscroll and can never arm the refresh.

While bound, the view's leading overscroll feeds `CupertinoRefreshControlState::pull`, the drag-end edge calls `release`, and `step_cupertino_refresh_controls_system` drives the child `CupertinoActivityIndicator` and emits `CupertinoRefreshTriggered` plus a `CupertinoHapticRequested` medium haptic once per threshold crossing. Unbound controls keep a deprecated subtree-drag fallback, and hosts can drive `pull`/`release`/`complete` directly. `.state()` returns the configured state, and `linked_scroll_entity()` reads the binding. Reduced Motion snaps retraction, and the control is an overlay with no sliver layout participation and no built-in semantics of its own. In the demo, choose the Default, Compact, or Tall preset (trigger 100/64/128 dp, extent 60/44/72 dp, radius 14/11/16 dp) and drag the custom bouncing scroll view down to watch pull extent, threshold crossing, refresh hold, and retract; the Phase readout tracks pull progress and the trigger log counts crossings.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinosliverrefreshcontrol" title="CupertinoSliverRefreshControl interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinosliverrefreshcontrol)

## Try it

Choose Default, Compact, or Tall in the preset control (trigger 100/64/128 dp, extent 60/44/72 dp, radius 14/11/16 dp) and drag the Bound bouncing scroll view · 24 rows downward from the top. Release short of the preset trigger distance to see the indicator retract, or pull past it to fire a refresh and enter the hold; during that hold, press Complete Refresh or wait 1.6 s for auto-completion while the Phase readout tracks pulled distance, progress, and armed state and the log counts triggers. Changing the preset rebuilds the list and control.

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
