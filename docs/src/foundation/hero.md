# Hero

`Hero` marks a shared element that can fly between two layouts, mirroring Flutter's hero concept without a navigator. Use it when the same element must animate from one place to another.

## Usage

Create a hero with `Hero::new(tag)` or the typed `Hero::typed::<T>()`. `HeroTag` accepts strings or `TypeId`s.

Bevy has no route stack, so the host explicitly pairs a source and a destination in `HeroRegistry::register`. Trigger flights with `start_flight(tag, duration, curve, reverse_curve)`, `start_reverse_flight(...)`, or `request_flight(HeroFlightRequest)`.

Mount the `HeroRegistry` on an `OverlayHost`, or pass `.overlay_host(...)` on a request.

## Options

| Method | Effect |
| --- | --- |
| `.curve(...)` | Set the flight curve. Defaults to `FastOutSlowIn`. |
| `.arc_control_point(Vec2)` | Set the control point for an arc-shaped path. |
| `.flight_shuttle_builder(\|\| ...)` | Build the flying shuttle. |
| `.placeholder_builder(\|size\| ...)` | Build an optional placeholder under the origin. |
| `.create_rect_tween(...)` | Set how the flight rectangle is created. |

Rect paths can be linear or arc-shaped through `CreateHeroRectTween`, including `LinearHeroRectTween` and `ClosureHeroRectTween`.

## Behaviour

- A flight hides both heroes' content, spawns an optional placeholder under the origin, and mounts a shuttle on the overlay.
- With no builder, the default shuttle reparents the arrival hero's children for the flight.
- Builder precedence is request, then destination, then source.
- On arrival, the shuttle despawns. The destination becomes visible for a push, and the source becomes visible for a pop.
- `AnimatedPrimitiveCompleted` is emitted for the arriving hero on arrival.
- Mid-flight requests divert to the current destination. A vanishing target lands cancelled.
- `HeroMode::Disabled` drops requests.
- Under `UiMotionConfig`, flights follow `ReducedMotionStyle::Scale` or `Snap`.

The demo registers source `96×96` and destination `156×128` heroes tagged `"avatar"` in a `HeroRegistry` mounted on an `OverlayHost`. **Fly to destination** starts a `0.6 s` `FastOutSlowIn` push flight. **Fly back (reverse)** starts the matching pop flight, and the status line reports the flight type or landing completion.

## Limitations

There is no `HeroController` route hook and no `transitionOnUserGestures` concept. Hosts pair and launch every flight explicitly.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-hero" title="Hero interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-hero)

## Try it

1. Press **Fly to destination** to send the shuttle across the stage.
2. Press **Fly back (reverse)** for the return pop flight.
3. Press the other button mid-flight to see the request divert or reverse.

Watch the status line report the flight type and landing completion. Duration and curve are fixed at `0.6 s` `FastOutSlowIn`.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_foundation::prelude::*;

fn spawn_heroes(mut commands: Commands) {
    let source = Hero::new("card")
        .placeholder_builder(|size| Container::new().size_px(size.x, size.y).into_any())
        .child(Container::new().size_px(64.0, 64.0).rounded(12.0).bg(Color::srgb(0.3, 0.6, 0.9)))
        .spawn_into(&mut commands, None);
    let dest = Hero::new("card")
        .child(Container::new().size_px(140.0, 100.0).rounded(20.0).bg(Color::srgb(0.3, 0.6, 0.9)))
        .spawn_into(&mut commands, None);

    let mut registry = HeroRegistry::new();
    registry.register("card", source);
    registry.register("card", dest);
    let host = OverlayHost::spawn(&mut commands, None);
    commands.entity(host).insert(registry);
}

fn fly(mut registries: Query<&mut HeroRegistry>) {
    for mut registry in &mut registries {
        registry.start_flight("card", 0.35, EasingCurve::FastOutSlowIn, None);
    }
}
```
