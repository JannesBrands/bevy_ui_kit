# ValueNotifier

`ValueNotifier<T>` is an equality-gated `Resource` wrapper for state that drives the reactive foundation bindings. A plain Bevy resource notifies every observer on any mutable touch, even when a system writes the same value back; `ValueNotifier` fixes that by routing writes through `ValueNotifier::set(&mut notifier, next)`. The setter compares against the current value on the bypassed change-detection path, returns `false` and leaves the change tick untouched when the values are equal, and stores the new value plus flags the resource changed exactly once when they differ. That makes same-value writes free for `ReactiveText`, `ReactiveVisible`, `ReactiveProgress`, `ReactiveEffect`, `ReactiveBuilder`, and `KeyedList`.

The wrapper derives `Resource`, `Clone`, `Default`, `PartialEq`, and `Eq` (when `T` does), exposes `new`, `get`, `into_inner`, and `Deref`, and also offers `set_value` for a plain `&mut` holder outside a system. Register the notifier type itself with `AppReactiveUiExt::register_reactive_resource::<ValueNotifier<T>>()` and bind systems to `ValueNotifier<T>`; reading through the deref reaches the inner `T` directly. The demo pairs `Increment`, `Set same value`, and `Reset` buttons with a bound `Count` label and a status log: each button logs the boolean returned by `set`, so `Set same value` shows `notified=false; no tick bump` while `Increment` and `Reset` update the label when the value actually changes.

Accessibility-wise, treat the notifier as model state only: announcements are separate, so a status message built from a notifier still needs meaningful text or an explicit `announce` call. Note the main limitation of the ergonomics: taking a `ResMut` and mutating through `DerefMut` already bumps the change tick, so always write through `set` (or use `set_value` on owned state) to benefit from equality gating. `ValueNotifier` also keeps no subscriber list and emits no events of its own; Bevy change detection is the entire notification mechanism.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-valuenotifier" title="ValueNotifier interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-valuenotifier)

## Try it

Press `Set same value` repeatedly and confirm the bound `Count` label does not move while the log reports `notified=false; no tick bump`. Then press `Increment` or `Reset` and watch the bound `ReactiveText` label refresh while the log reports whether `set` returned `true` or `false`.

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
