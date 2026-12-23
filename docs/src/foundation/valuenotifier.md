# ValueNotifier

`ValueNotifier<T>` holds state for reactive bindings. Use it when a value must notify observers only on real change.

It is an equality-gated `Resource` wrapper.

A plain Bevy resource notifies on any mutable touch, even for the same value.

`ValueNotifier` fixes that.

## Usage

Route writes through `ValueNotifier::set(&mut notifier, next)`.

The setter compares against the current value on the bypassed change-detection path.

If equal, it returns `false` and leaves the change tick untouched.

If different, it stores the new value and flags the resource changed exactly once.

That makes same-value writes free for `ReactiveText`, `ReactiveVisible`, `ReactiveProgress`, `ReactiveEffect`, `ReactiveBuilder`, and `KeyedList`.

Register the type with `AppReactiveUiExt::register_reactive_resource::<ValueNotifier<T>>()`.

Bind systems to `ValueNotifier<T>`.

Reading through the deref reaches the inner `T` directly.

The wrapper derives `Resource`, `Clone`, `Default`, `PartialEq`, and `Eq` when `T` does.

It exposes `new`, `get`, `into_inner`, and `Deref`.

It also offers `set_value` for a plain `&mut` holder outside a system.

### Demo contents

The demo pairs `Increment`, `Set same value`, and `Reset` buttons with a bound `Count` label and a status log.

Each button logs the boolean returned by `set`.

`Set same value` shows `notified=false; no tick bump`.

`Increment` and `Reset` update the label when the value actually changes.

## Accessibility

Treat the notifier as model state only.

Announcements are separate.

A status message built from a notifier still needs meaningful text or an explicit `announce` call.

## Limitations

Taking a `ResMut` and mutating through `DerefMut` already bumps the change tick.

Always write through `set`, or use `set_value` on owned state, to benefit from equality gating.

`ValueNotifier` keeps no subscriber list.

It emits no events of its own.

Bevy change detection is the entire notification mechanism.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-valuenotifier" title="ValueNotifier interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-valuenotifier)

## Try it

- Press `Set same value` repeatedly.
- Confirm the bound `Count` label does not move.
- Check the log reports `notified=false; no tick bump`.
- Press `Increment` or `Reset` and watch the bound `ReactiveText` label refresh.

The log reports whether `set` returned `true` or `false`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

#[derive(Resource, Clone, PartialEq, Eq)]
struct Counter {
    count: i32,
}

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, UiFoundationPlugin))
        .insert_resource(ValueNotifier::new(Counter { count: 0 }))
        .register_reactive_resource::<ValueNotifier<Counter>>()
        .add_systems(Startup, spawn_ui)
        .add_systems(Update, bump)
        .run();
}

fn spawn_ui(mut commands: Commands) {
    commands.spawn((
        Text::new("0"),
        ReactiveText::<ValueNotifier<Counter>>::new(|n| format!("Count: {}", n.count)),
    ));
}

fn bump(mut counter: ResMut<ValueNotifier<Counter>>) {
    // A different value stores once and bumps the change tick.
    ValueNotifier::set(&mut counter, Counter { count: 1 });
    // An equal value is dropped without taking DerefMut or bumping the tick.
    ValueNotifier::set(&mut counter, Counter { count: 1 });
}
```
