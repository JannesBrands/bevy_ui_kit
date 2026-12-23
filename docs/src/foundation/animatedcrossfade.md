# AnimatedCrossFade

`AnimatedCrossFade` fades between two children. Use it to swap content with a cross-fade.

## Usage

Create it with `AnimatedCrossFade::new(show_first, duration)`. Supply the layers with `.first(child)` and `.second(child)`.

Retarget the spawned `AnimatedCrossFadeState` with `toggle()` or `set_show_first(bool)`.

## Options

| Method | Effect |
| --- | --- |
| `.curve(...)` | Set the fade curve for both layers. |
| `.first_curve(...)` / `.second_curve(...)` | Set a curve for one layer only. |
| `.reverse_duration(...)` | Set the hide duration. |
| `.alignment(Alignment)` | Set alignment. The default is `TopCenter`. |
| `.clip_behavior(UiClipBehavior)` | Set clipping. The default is `HardEdge`. |
| `.size_curve(...)` | Tween container size. The default is linear. |
| `.size_curve_none()` | Do not tween container size. |

`CrossFadeLayoutBuilder::Stack` is the only layout builder. It is recorded for API parity.

## Behaviour

### Layout

Both children sit in opacity layers in one grid cell. The container sizes itself to the larger child by default.

With a `size_curve`, the container measures both layers. It tweens width and height toward the shown child.

### Motion and events

One progress controller runs from `0.0` (first child) to `1.0` (second child). Retargeting is proportional. Interrupt at progress `p` and the fade reaches the opposite end in the remaining fraction of the full duration.

`first_value()` and `second_value()` report the shaped opacities. `AnimatedPrimitiveCompleted` fires once when the transition settles.

Under `UiMotionConfig`, timed fades follow `ReducedMotionStyle::Scale` or `Snap`.

## Limitations

- Custom `layoutBuilder` callbacks are not modelled.
- Flutter's `excludeBottomFocus` option is not modelled. Both layers stay present and take part in layout.

The demo status line reports the pending child and completion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedcrossfade" title="AnimatedCrossFade interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedcrossfade)

## Try it

- Press **Switch first / second**. The blue `230×110` first child and the orange `320×170` second child cross-fade over `0.45 s` with `EaseInOut`. The reverse duration is `0.30 s`. Size uses `EaseInOutCubic`.
- Press it again mid-fade. The fade and size tween retarget proportionally.
- Watch the status line. It reports the incoming child and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::AnimatedCrossFadeState;

#[derive(Component)]
struct FadeCard;

fn spawn_cross_fade(mut commands: Commands) {
    let entity = AnimatedCrossFade::new(true, 0.3)
        .curve(EasingCurve::EaseInOut)
        .first(UiText::new("Front"))
        .second(UiText::new("Back"))
        .size_curve(EasingCurve::EaseOut)
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(FadeCard);
}

fn toggle(mut cards: Query<&mut AnimatedCrossFadeState, With<FadeCard>>) {
    for mut state in &mut cards {
        state.toggle();
    }
}
```
