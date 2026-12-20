# AnimatedSwitcher

`AnimatedSwitcher` fades between changing children, mirroring Flutter's default switcher behaviour. Create it with `AnimatedSwitcher::new(duration)`, supply an optional initial child with `.child(...)`, and give that child an identity with `.key("...")` when duplicate switches should be ignored. Configure `.duration(...)`, `.reverse_duration(...)`, `.switch_in_curve(...)`, and `.switch_out_curve(...)`; both curves default to `EasingCurve::Linear`. `SwitcherLayoutBuilder::Stack` is the only layout builder and is currently recorded for API parity.

After spawn, call `AnimatedSwitcherState::switch_to(&mut commands, child)` or `switch_to_keyed(&mut commands, key, child)` from a system. A keyed switch to the same key is a no-op and returns `None`; an unkeyed switch clears the identity key. Layers occupy the same grid cell of a centered host, so the host sizes to its largest layer and centers smaller ones. The incoming child fades from `0.0` to `1.0` over the forward duration and curve; the outgoing child fades out over the reverse duration scaled by its rendered opacity. If a fade-in is interrupted, the outgoing leg retraces the same in-curve instead of jumping to the switch-out curve. Outgoing layers are despawned when their fade completes, and `AnimatedPrimitiveCompleted` fires when the incoming fade settles.

The demo cycles through four keyed `230×112` children (blue, orange, green, and purple) inside a fixed `360×180` host. Each **Next child** press switches to the next key over `0.4 s` with `EaseOutCubic` on the way in and `0.25 s` with `EaseIn` on the way out, while the status line names the incoming child and completion. Under `UiMotionConfig`, timed fades follow `ReducedMotionStyle::Scale` or `Snap`. Only the default fade transition and stack layout are modelled; custom transition builders and custom layout builders are not supported.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedswitcher" title="AnimatedSwitcher interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedswitcher)

## Try it

Press **Next child** to cycle through the four keyed children, pressing again mid-fade to interrupt the outgoing child and watch it retrace the in-curve rather than jump to the switch-out curve. Watch the status line report the incoming child and timing, and note that repeating the current key in code would be a no-op.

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
