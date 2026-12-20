# ControlledSync

`ControlledSync<V>` is the shared reconciliation core for design-system bridges that pair a native widget component with the widget's own state. The marker component stores the last agreed value as `Option<V>`: start with `ControlledSync::new()` for no consensus yet or `ControlledSync::adopted(value)` at spawn, inspect with `last_agreed()`, update with `adopt`, and clear with `reset`. The free function `reconcile(native: Option<&V>, own: &V, sync: &mut ControlledSync<V>) -> ControlledOutcome<V>` decides. It compares both sides against the stored consensus and returns `ControlledOutcome::Native(value)` when the native side leads, `Own(value)` when the own side leads, or `Unchanged(value)` when no new agreement is needed; `value()`, `is_native()`, `is_own()`, and `is_unchanged()` are convenience accessors.

Rules are ordered: if both sides moved since the consensus and now agree, the outcome is `Unchanged` with the consensus advanced; if both moved to disagreeing values, the native side leads unconditionally (no proposal counters); a native-only move leads native, an own-only move leads own, and an absent native side falls back to own state. Callers own the presence gate, initialise own state from native with `adopted` at spawn, avoid registering `*_self_update` systems for bridged widgets, and emit change events only for `Native` or `Own`. In the demo, `Native +1`, `Own +1`, `Both +1`, and `Reset` buttons drive integer `Native widget value` and `Own state value` cards with `ControlledSync last agreed` and status readouts; `Both +1` moves both sides equally for an `Unchanged` outcome, while `Reset` zeroes both sides and adopts 0.

Accessibility: keep the native widget's semantics, focus, and keyboard handling authoritative, update labels or values when reconciliation changes state, and avoid double-announcing changes. Limitations: `ControlledSync` is only a marker plus a decision helper—it has no observers, painting, or event plumbing; `V` must be `Clone + PartialEq`; equal-value conflicts are indistinguishable from agreement; and `Unchanged` can still advance consensus when both sides propose the same new value.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-controlledsync" title="ControlledSync interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-controlledsync)

## Try it

Press `Native +1` and watch the own card copy the new value while the status line reports `Native leads`; press `Own +1` and watch the native card follow with `Own leads`. Press `Both +1` to advance both cards equally and confirm the status reports `Unchanged` with the last-agreed value updated. Press `Reset` to return both cards and the consensus to 0.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

#[derive(Component, Clone, PartialEq)]
struct NativeSlider(f32);

#[derive(Component, Clone, PartialEq)]
struct OwnSlider(f32);

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, UiFoundationPlugin))
        .add_systems(Startup, spawn_widget)
        .add_systems(Update, reconcile_slider)
        .run();
}

fn spawn_widget(mut commands: Commands) {
    commands.spawn((
        ControlledSync::adopted(0.5_f32),
        NativeSlider(0.5),
        OwnSlider(0.5),
    ));
}

fn reconcile_slider(
    mut widgets: Query<(&mut ControlledSync<f32>, &mut NativeSlider, &mut OwnSlider)>,
) {
    for (mut sync, mut native, mut own) in &mut widgets {
        match reconcile(Some(&native.0), &own.0, &mut sync) {
            ControlledOutcome::Native(value) => own.0 = value,
            ControlledOutcome::Own(value) => native.0 = value,
            ControlledOutcome::Unchanged(_) => {}
        }
    }
}
```
