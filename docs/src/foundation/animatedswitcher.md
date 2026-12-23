# AnimatedSwitcher

`AnimatedSwitcher` fades between changing children. Use it when the child changes and you want a fade instead of an abrupt swap. It mirrors Flutter's default switcher behaviour.

## Usage

Create it with `AnimatedSwitcher::new(duration)`.

Add an optional initial child with `.child(...)`.

After spawn, call `AnimatedSwitcherState::switch_to(&mut commands, child)` or `switch_to_keyed(&mut commands, key, child)` from a system.

## Options

| Method | Effect |
|---|---|
| `.child(...)` | Optional initial child |
| `.key("...")` | Child identity for ignoring duplicate switches |
| `.duration(...)` | Forward duration |
| `.reverse_duration(...)` | Reverse duration for the outgoing child |
| `.switch_in_curve(...)` | Incoming curve; defaults to `EasingCurve::Linear` |
| `.switch_out_curve(...)` | Outgoing curve; defaults to `EasingCurve::Linear` |

## Behaviour

- A keyed switch to the same key is a no-op and returns `None`.
- An unkeyed switch clears the identity key.
- Layers occupy the same grid cell of a centered host.
- The host sizes to its largest layer and centers smaller ones.
- The incoming child fades from `0.0` to `1.0` over the forward duration and curve.
- The outgoing child fades out over the reverse duration scaled by its rendered opacity.
- If a fade-in is interrupted, the outgoing leg retraces the same in-curve instead of jumping to the switch-out curve.
- Outgoing layers are despawned when their fade completes.
- `AnimatedPrimitiveCompleted` fires when the incoming fade settles.
- Under `UiMotionConfig`, timed fades follow `ReducedMotionStyle::Scale` or `Snap`.
- The demo cycles through four keyed `230×112` children (blue, orange, green, and purple) inside a fixed `360×180` host.
- Each **Next child** press switches to the next key over `0.4 s` with `EaseOutCubic` on the way in and `0.25 s` with `EaseIn` on the way out.
- The status line names the incoming child and completion.

## Limitations

- Only the default fade transition is modelled; custom transition builders are not supported.
- Only the stack layout is modelled; custom layout builders are not supported.
- `SwitcherLayoutBuilder::Stack` is the only layout builder and is currently recorded for API parity.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedswitcher" title="AnimatedSwitcher interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedswitcher)

## Try it

- Press **Next child** to cycle through the four keyed children.
- Press again mid-fade to interrupt the outgoing child and watch it retrace the in-curve rather than jump to the switch-out curve.
- Watch the status line report the incoming child and timing.
- Note that repeating the current key in code would be a no-op.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::AnimatedSwitcherState;

#[derive(Component)]
struct SwitcherDemo;

fn spawn_switcher(mut commands: Commands) {
    let entity = AnimatedSwitcher::new(0.25)
        .switch_in_curve(EasingCurve::EaseOut)
        .switch_out_curve(EasingCurve::EaseIn)
        .child(UiText::new("One"))
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(SwitcherDemo);
}

fn show_two(
    mut commands: Commands,
    mut switchers: Query<&mut AnimatedSwitcherState, With<SwitcherDemo>>,
) {
    for mut state in &mut switchers {
        let _ = state.switch_to_keyed(&mut commands, "two", UiText::new("Two"));
    }
}
```
