# AnimatedPadding

`AnimatedPadding` animates a container's `Node::padding` while its children reflow through layout. Create it with `AnimatedPadding::new(duration)` for timed transitions or `AnimatedPadding::new_spring(spring)` for a spring driver, and seed the starting edges through `Styled::padding`, `.padding_xy(...)`, or `.padding_rect(...)`. The spawned `AnimatedPaddingState` stores one spring per edge (`left`, `top`, `right`, `bottom`) plus optional timed curves. Call `set_target_padding(UiRect)` to use the installed driver or `set_timed_padding(UiRect, duration, curve)` for an explicit timed transition; `padding_value()` reports the rendered edges.

Only `Val::Px` edges animate; non-pixel values are ignored and unseeded edges stay untouched as `Val::Auto`. Timed transitions default to `EasingCurve::Linear`, can be adjusted with `.curve(...)`, and emit `AnimatedPrimitiveCompleted` once when the whole edge group settles; `.on_end(false)` suppresses the event. Retargeting any edge re-seeds the existing timed edges from their rendered values so they share one clock. Padding changes are layout-affecting, so children move every frame rather than merely painting differently.

The demo alternates a single container between `12 px` and `48 px` padding on all four edges over `0.5 s` with `EaseOutCubic`, letting you watch the inner content reflow. The child is anchored at the start corner (not centred, which would hide symmetric padding changes) inside a `340x200` box that still fits the `160x84` child at `48 px` insets. The status line shows the requested inset and completion. Under `UiMotionConfig`, timed padding transitions run at 20× speed with `ReducedMotionStyle::Scale` or snap with `Snap`, and spring-driven edges always snap. `AnimatedPadding` does not interpolate percentage or `Auto` edges and does not animate alignment; use `AnimatedBox` when padding should travel together with size, radius, or background colour.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedpadding" title="AnimatedPadding interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedpadding)

## Try it

Press **Animate padding** to toggle all four edges between `12 px` and `48 px` and watch the child content reflow as the padding tween runs. Press it again mid-transition to retarget from the rendered edges, and watch the status line report the new inset and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy::ui::{UiRect, Val};
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::AnimatedPaddingState;

#[derive(Component)]
struct PaddingDemo;

fn spawn_padding(mut commands: Commands) {
    let entity = AnimatedPadding::new(0.3)
        .padding(8.0)
        .curve(EasingCurve::EaseOut)
        .child(UiText::new("Reflowing content"))
        .spawn_into(&mut commands, None);
    commands.entity(entity).insert(PaddingDemo);
}

fn widen(mut paddings: Query<&mut AnimatedPaddingState, With<PaddingDemo>>) {
    for mut state in &mut paddings {
        state.set_target_padding(UiRect::all(Val::Px(24.0)));
    }
}
```
