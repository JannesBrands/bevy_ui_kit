# AnimatedPhysicalModel

`AnimatedPhysicalModel` animates elevation, fill colour, shadow colour, and corner radius together. Use it for a card or tile that lifts and restyles at once.

## Usage

Create it with `AnimatedPhysicalModel::new(PhysicalModelStyle::new(elevation, color, shadow_color, border_radius), duration)`. The initial target applies at spawn.

Retarget the spawned `AnimatedPhysicalModelState` with `set_target(style)` or `set_timed(style, duration, curve)`. Use `set_target_elevation`, `set_target_color`, `set_target_shadow_color`, or `set_target_border_radius` for one property.

## Options

| Method | Effect |
| --- | --- |
| `.duration(...)` | Set the transition duration. |
| `.curve(...)` | Set the curve. The default is linear. |
| `.on_end(bool)` | Emit `AnimatedPrimitiveCompleted` at settle. |
| `.shape(...)` | Set `PhysicalModelShape::Rectangle` or `PhysicalModelShape::Circle`. Static. |
| `.clip_behavior(UiClipBehavior)` | Set clipping. Static. |
| `.animate_color(false)` | Exclude fill colour from tweening. |
| `.animate_shadow_color(false)` | Exclude shadow colour from tweening. |

## Behaviour

### Theming

Elevation maps to one `BoxShadow` layer. The vertical offset is `elevation * 0.5`. The blur radius is `elevation * 1.5`. Zero elevation paints no shadow.

A circle uses `BorderRadius::MAX` at spawn. It ignores animated radius writes.

### Motion and events

Changing any animated property re-bases the whole timed group. `AnimatedPrimitiveCompleted` emits once at settle.

Disabled colour tweens snap on retarget. They do not join the timed group.

Under `UiMotionConfig`, timed transitions follow `ReducedMotionStyle::Scale` or `Snap`.

## Limitations

- There is no spring constructor. Only the timed builder exists.
- `shape` and `clip_behavior` are static. They do not animate, matching Flutter.

The demo status line names the active style and completion.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedphysicalmodel" title="AnimatedPhysicalModel interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedphysicalmodel)

## Try it

- Press **Elevate / flatten**. The tile switches between a low blue style (elevation `4`, radius `18`, shadow alpha `0.45`) and an elevated orange style (elevation `22`, radius `44`, shadow alpha `0.55`) over `0.5 s` with `EaseOutCubic`.
- Watch elevation, corner radius, fill colour, and shadow change together.
- Press again mid-transition to retarget. Read the status line for the current style values and completion.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;
use bevy_ui_foundation::motion::{AnimatedPhysicalModelState, PhysicalModelStyle};

#[derive(Component)]
struct ModelDemo;

fn spawn_model(mut commands: Commands) {
    let entity = AnimatedPhysicalModel::new(
        PhysicalModelStyle::new(2.0, Color::WHITE, Color::BLACK, 12.0),
        0.35,
    )
    .curve(EasingCurve::EaseOut)
    .child(Container::new().size_px(80.0, 80.0))
    .spawn_into(&mut commands, None);
    commands.entity(entity).insert(ModelDemo);
}

fn raise(mut models: Query<&mut AnimatedPhysicalModelState, With<ModelDemo>>) {
    for mut state in &mut models {
        state.set_target(PhysicalModelStyle::new(
            14.0,
            Color::srgb(0.9, 0.95, 1.0),
            Color::BLACK,
            24.0,
        ));
    }
}
```
