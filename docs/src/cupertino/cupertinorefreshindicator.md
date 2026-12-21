# CupertinoRefreshIndicator

`CupertinoRefreshIndicator` is the marker component stamped on the `CupertinoActivityIndicator` child that a refresh control drives, not a standalone widget builder. Its public fields `owner` and `radius_dp` link the spinner to its `CupertinoRefreshControlState`, which is attached to the `CupertinoSliverRefreshControl` root (covered in the next sample). Pull-to-refresh behavior lives in the five-phase `CupertinoRefreshIndicatorMode` state machine: `Inactive`, `Drag`, `Armed`, `Refresh`, and `Done`. Defaults are a 100 dp trigger distance (`REFRESH_TRIGGER_PULL_DISTANCE_DP`), a 60 dp held extent (`REFRESH_INDICATOR_EXTENT_DP`), and a 14 dp spinner radius (`REFRESH_ACTIVITY_INDICATOR_RADIUS_DP`).

While the user pulls, the indicator stays partially revealed with `progress()` driving tick count and fading in over the first 35% of the trigger distance. Crossing the threshold emits `CupertinoRefreshTriggered` once per pull and requests a medium haptic; releasing an armed pull enters `Refresh`, and calling `complete()` moves to `Done`, where the spinner keeps spinning while its radius shrinks by `retract_progress()` as a spring retracts the indicator. An aborted drag springs home while remaining in `Drag` until it reaches zero. Reduced Motion snaps retraction instead of animating the spring. Hosts observe `CupertinoRefreshTriggered` and later call `complete()`; deterministic hosts can also drive `CupertinoRefreshControlState` by calling `pull`, `release`, and `complete` directly. In the demo, pull the list down, release below and past the threshold, and watch the phase readout and trigger log. Because the control is an overlay, it has no sliver layout height and needs a bouncing scroll view to arm.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinorefreshindicator" title="CupertinoRefreshIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinorefreshindicator)

## Try it

Drag the Bouncing scroll view · 24 rows downward. Release before 100 dp to watch the determinate spinner retract, or pull past 100 dp to emit `CupertinoRefreshTriggered` and arm the refresh; release to enter the refresh hold with the 60 dp extent. During that hold, press Complete Refresh or wait for the 1.6 s auto-complete to finish, then watch the spinner retract while the Phase readout tracks mode, pulled distance, progress, and armed state and the log counts triggers.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_cupertino::components::feedback::{
    CupertinoRefreshControlState, CupertinoRefreshIndicator, CupertinoRefreshTriggered,
};

fn on_refresh_triggered(
    trigger: On<CupertinoRefreshTriggered>,
    mut controls: Query<&mut CupertinoRefreshControlState>,
    indicators: Query<&CupertinoRefreshIndicator>,
) {
    info!("refresh triggered on {:?}", trigger.entity);
    for indicator in &indicators {
        if indicator.owner == trigger.entity {
            info!("spinner radius: {}", indicator.radius_dp);
        }
    }
    if let Ok(mut state) = controls.get_mut(trigger.entity) {
        state.release();
        state.complete();
    }
}
```
