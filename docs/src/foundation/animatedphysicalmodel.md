# AnimatedPhysicalModel

`AnimatedPhysicalModel` mirrors Flutter's widget for animating elevation, fill colour, shadow colour, and corner radius together. Create it with `AnimatedPhysicalModel::new(PhysicalModelStyle::new(elevation, color, shadow_color, border_radius), duration)`; the initial target is applied immediately at spawn. Configure the transition with `.duration(...)`, `.curve(...)` (linear by default), and `.on_end(bool)`. Static geometry options are `.shape(PhysicalModelShape::Rectangle | PhysicalModelShape::Circle)` and `.clip_behavior(UiClipBehavior)`. Colours can be excluded from tweening with `.animate_color(false)` or `.animate_shadow_color(false)`.

Retarget the spawned `AnimatedPhysicalModelState` with `set_target(style)`, `set_timed(style, duration, curve)`, or the per-property helpers `set_target_elevation`, `set_target_color`, `set_target_shadow_color`, and `set_target_border_radius`. Elevation maps generically to a single `BoxShadow` layer: vertical offset is `elevation * 0.5`, blur radius is `elevation * 1.5`, and zero elevation paints no shadow. Changing any animated property re-bases the whole timed group and emits `AnimatedPrimitiveCompleted` once at settle. A circle uses `BorderRadius::MAX` at spawn and ignores animated radius writes; disabled colour tweens snap on retarget and do not join the timed group.

The demo switches a single tile between a low blue style (elevation `4`, radius `18`, shadow alpha `0.45`) and an elevated orange style (elevation `22`, radius `44`, shadow alpha `0.55`) over `0.5 s` with `EaseOutCubic`. The status line names the active style and completion. Under `UiMotionConfig`, timed transitions follow `ReducedMotionStyle::Scale` or `Snap`. This widget has only a timed builder and no spring constructor, and `shape` and `clip_behavior` are intentionally static rather than animated, matching Flutter.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-animatedphysicalmodel" title="AnimatedPhysicalModel interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-animatedphysicalmodel)

## Try it

Press **Elevate / flatten** to alternate between the low blue style and the elevated orange style, watching elevation, corner radius, fill colour, and shadow change together. Press it again mid-transition to retarget, and read the status line for the current style values and completion.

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
