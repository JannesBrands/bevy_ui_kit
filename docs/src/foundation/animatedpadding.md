# AnimatedPadding

`AnimatedPadding` animates a container's `Node::padding`. Children reflow as the edges change. Use it to open or close space around content.

## Usage

Create it with `AnimatedPadding::new(duration)` for a timed transition. Use `AnimatedPadding::new_spring(spring)` for a spring driver.

Seed the starting edges with `Styled::padding`, `.padding_xy(...)`, or `.padding_rect(...)`.

The spawned `AnimatedPaddingState` stores one spring per edge (`left`, `top`, `right`, `bottom`), plus optional timed curves. Call `set_target_padding(UiRect)` for the installed driver. Call `set_timed_padding(UiRect, duration, curve)` for an explicit transition. `padding_value()` reports the rendered edges.

## Options

| Method | Effect |
| --- | --- |
| `.curve(...)` | Set the timed curve. The default is `EasingCurve::Linear`. |
| `.on_end(false)` | Suppress `AnimatedPrimitiveCompleted`. |

## Behaviour

### Layout

Padding changes affect layout. Children move every frame. This is not a paint-only change.

Only `Val::Px` edges animate. Non-pixel values are ignored. Unseeded edges stay untouched as `Val::Auto`.

### Motion and events

Timed transitions emit `AnimatedPrimitiveCompleted` once when the whole edge group settles. `.on_end(false)` suppresses the event.

Retarget any edge and the existing timed edges re-seed from their rendered values. All timed edges share one clock.

Under `UiMotionConfig`, timed transitions run at `20×` speed with `ReducedMotionStyle::Scale`, or snap with `Snap`. Spring-driven edges always snap.

## Limitations

- Percentage and `Auto` edges do not interpolate.
- Alignment does not animate.
- Use `AnimatedBox` when padding must travel with size, radius, or background colour.

The demo status line shows the requested inset and completion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedpadding" title="AnimatedPadding interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedpadding)

## Try it

- Press **Animate padding**. All four edges toggle between `12 px` and `48 px` over `0.5 s` with `EaseOutCubic`. Watch the content reflow.
- The child sits at the start corner, not centred. A centred child would hide symmetric padding changes. The `340x200` box still fits the `160x84` child at `48 px` insets.
- Press again mid-transition to retarget from the rendered edges. The status line reports the new inset and completion.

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
