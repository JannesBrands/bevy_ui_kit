# Hero

`Hero` marks a shared element that can fly between two layouts, mirroring Flutter's hero concept without a navigator. Create a hero with `Hero::new(tag)` or the typed `Hero::typed::<T>()`, optionally setting `.curve(...)` (default `FastOutSlowIn`), `.arc_control_point(Vec2)`, `.flight_shuttle_builder(|| ...)`, `.placeholder_builder(|size| ...)`, and `.create_rect_tween(...)`. `HeroTag` accepts strings or `TypeId`s. Bevy has no route stack, so the host explicitly pairs a source and destination in `HeroRegistry::register` and triggers flights with `start_flight(tag, duration, curve, reverse_curve)`, `start_reverse_flight(...)`, or `request_flight(HeroFlightRequest)`.

Mount the `HeroRegistry` on an `OverlayHost` (or pass `.overlay_host(...)` on a request). A flight hides both heroes' content, spawns an optional placeholder under the origin, and mounts a shuttle on the overlay. With no builder, the default shuttle reparents the arrival hero's children for the flight; builder precedence is request, then destination, then source. Rect paths can be linear or arc-shaped through `CreateHeroRectTween` (`LinearHeroRectTween`, `ClosureHeroRectTween`). On arrival the shuttle despawns, the destination becomes visible for a push (the source for a pop), and `AnimatedPrimitiveCompleted` is emitted for the arriving hero. Mid-flight requests divert to the current destination, while a vanishing target lands cancelled. `HeroMode::Disabled` drops requests.

The demo registers source `96×96` and destination `156×128` heroes tagged `"avatar"` in a `HeroRegistry` mounted on an `OverlayHost`. **Fly to destination** starts a `0.6 s` `FastOutSlowIn` push flight, **Fly back (reverse)** starts the matching pop flight, and the status line reports the flight type or landing completion. Under `UiMotionConfig`, flights follow `ReducedMotionStyle::Scale` or `Snap`. There is no `HeroController` route hook and no `transitionOnUserGestures` concept; hosts pair and launch every flight explicitly.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-hero" title="Hero interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-hero)

## Try it

Press **Fly to destination** to send the shuttle across the stage and **Fly back (reverse)** for the return pop flight; trigger the other button mid-flight to see the request divert or reverse. Watch the status line report the flight type and landing completion; duration and curve are fixed at `0.6 s` `FastOutSlowIn`.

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
