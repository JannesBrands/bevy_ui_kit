# ControlledSync

`ControlledSync<V>` is the shared reconciliation core for design-system bridges. It pairs a native widget component with the widget's own state.

## Usage

The marker component stores the last agreed value as `Option<V>`. Start with `ControlledSync::new()` for no consensus yet. Or start with `ControlledSync::adopted(value)` at spawn.

Call `reconcile(native: Option<&V>, own: &V, sync: &mut ControlledSync<V>) -> ControlledOutcome<V>`. It compares both sides against the stored consensus.

Callers own the presence gate. Initialise own state from native with `adopted` at spawn. Avoid registering `*_self_update` systems for bridged widgets. Emit change events only for `Native` or `Own`.

## Options

| Method | Effect |
| --- | --- |
| `last_agreed()` | Inspects the stored consensus. |
| `adopt` | Updates the stored consensus. |
| `reset` | Clears the stored consensus. |

`ControlledOutcome` accessors are `value()`, `is_native()`, `is_own()`, and `is_unchanged()`.

## Behaviour

`reconcile` returns one of these outcomes. The accessors above read the outcome.

- `ControlledOutcome::Native(value)` when the native side leads.
- `Own(value)` when the own side leads.
- `Unchanged(value)` when no new agreement is needed.

Rules are ordered:

1. If both sides moved since the consensus and now agree, the outcome is `Unchanged`. The consensus advances.
2. If both sides moved to disagreeing values, the native side leads unconditionally. There are no proposal counters.
3. A native-only move leads native.
4. An own-only move leads own.
5. An absent native side falls back to own state.

## Accessibility

- Keep the native widget's semantics, focus, and keyboard handling authoritative.
- Update labels or values when reconciliation changes state.
- Avoid double-announcing changes.

## Limitations

- `ControlledSync` is only a marker plus a decision helper. It has no observers, painting, or event plumbing.
- `V` must be `Clone + PartialEq`.
- Equal-value conflicts are indistinguishable from agreement.
- `Unchanged` can still advance consensus when both sides propose the same new value.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-controlledsync" title="ControlledSync interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-controlledsync)

## Try it

The demo drives integer cards and readouts. The cards are `Native widget value` and `Own state value`. The readouts include `ControlledSync last agreed` and a status line.

1. Press `Native +1`. Watch the own card copy the new value. The status line reports `Native leads`.
2. Press `Own +1`. Watch the native card follow. The status reports `Own leads`.
3. Press `Both +1`. Both sides move equally and both cards advance equally. Confirm the status reports `Unchanged` with the last-agreed value updated.
4. Press `Reset`. Both cards and the consensus return to `0`. Both sides are zeroed and `0` is adopted.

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
