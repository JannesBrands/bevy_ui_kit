# CupertinoRefreshIndicator

`CupertinoRefreshIndicator` is the marker component stamped on the `CupertinoActivityIndicator` child that a refresh control drives.

It is not a standalone widget builder.

## Usage

Its public fields link the spinner to its state:

- `owner`
- `radius_dp`

`owner` links to `CupertinoRefreshControlState`. That state is attached to the `CupertinoSliverRefreshControl` root.

Pull-to-refresh behavior lives in the five-phase `CupertinoRefreshIndicatorMode` state machine:

1. `Inactive`
2. `Drag`
3. `Armed`
4. `Refresh`
5. `Done`

Hosts observe `CupertinoRefreshTriggered`. Later, hosts call `complete()`.

Deterministic hosts can also drive `CupertinoRefreshControlState` directly. Call `pull`, `release`, and `complete`.

## Options

| Item | Default |
| --- | --- |
| Trigger distance | `100 dp` (`REFRESH_TRIGGER_PULL_DISTANCE_DP`) |
| Held extent | `60 dp` (`REFRESH_INDICATOR_EXTENT_DP`) |
| Spinner radius | `14 dp` (`REFRESH_ACTIVITY_INDICATOR_RADIUS_DP`) |

## Behaviour

### While pulling

- The indicator stays partially revealed.
- `progress()` drives the tick count.
- It fades in over the first `35%` of the trigger distance.

### Trigger and release

- Crossing the threshold emits `CupertinoRefreshTriggered` once per pull.
- Crossing the threshold requests a medium haptic.
- Releasing an armed pull enters `Refresh`.

### Completion

- Calling `complete()` moves to `Done`.
- In `Done`, the spinner keeps spinning.
- Its radius shrinks by `retract_progress()`. A spring retracts the indicator.
- An aborted drag springs home. It remains in `Drag` until it reaches zero.
- Reduced Motion snaps retraction. It does not animate the spring.

## Limitations

- Because the control is an overlay, it has no sliver layout height.
- It needs a bouncing scroll view to arm.

## Interactive demo

<iframe src="../../demo/cupertino/?sample=cupertino-cupertinorefreshindicator" title="CupertinoRefreshIndicator interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/cupertino/?sample=cupertino-cupertinorefreshindicator)

## Try it

- Drag the `Bouncing scroll view · 24 rows` downward.
- Release before `100 dp`. Watch the determinate spinner retract.
- Or pull past `100 dp` to emit `CupertinoRefreshTriggered` and arm the refresh.
- Release to enter the refresh hold, with the `60 dp` extent.
- During that hold, press `Complete Refresh`. Or wait for the `1.6 s` auto-complete to finish.
- Watch the spinner retract.
- The `Phase` readout tracks mode, pulled distance, progress, and armed state. The log counts triggers.
- In the demo, pull the list down. Release below and past the threshold. Watch the phase readout and trigger log.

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
