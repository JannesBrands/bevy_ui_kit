# ScrollController & PrimaryScrollController

Programmatic scrolling is message-driven and entity-based. `ScrollHandle` is a copyable reference to one view entity; `jump_scroll_to` and `animate_scroll_to` write `ScrollTo`, consumed by the scroll sync pass. On the state itself, `ScrollViewState::jump_to` applies an unclamped `forcePixels`-style target and then settles ballistically, so an out-of-range jump returns inside the legal range under clamping. `jump_to_without_settling` keeps the raw offset without settling, and `animate_to` interpolates over a duration and `EasingCurve`, reporting completion through `ScrollAnimationCompleted`.

For many views at once, `ScrollControllerHandle::new("main")` names a `ControllerId`; attach roots with `ScrollView::controller("main")`, which inserts `ScrollControllerMembership` and reconciles into `ScrollControllerRegistry`. `ScrollToController` and `ScrollToPage` fan out to every attached view through `jump_to`, `animate_to`, `next_page`, and `previous_page`. `PrimaryScrollController` is an app-wide fallback target; a pane can shadow it with `PrimaryScrollControllerComponent`. Mark one view with `.primary(true)` to add `PrimaryScrollView`, then `ScrollToTop::all()` or `ScrollToTop::scoped(entity)` animates in-scope primary views to the top.

The demo shows two 200 px-tall lists attached to the shared controller id `"demo-scroll"`; the left view also sets `.primary(true)` and the panel carries `PrimaryScrollControllerComponent::controller("demo-scroll")`. The **Controller jump to 280** button drives both views to 280 px at once, **Controller animate to top** animates both to the top over 0.3 s, and **ScrollToTop (primary)** animates only the left primary view to the top. Roots expose AccessKit scroll actions and value semantics, and keyboard scrolling shares the same state. Known limitations: there is no controller object holding a world, an animation aborted at a clamping boundary reports `completed: false`, and controller requests addressed to a controller with no attached views are simply dropped.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scrollcontroller-primaryscrollcontroller" title="ScrollController & PrimaryScrollController interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scrollcontroller-primaryscrollcontroller)

## Try it

Press **Controller jump to 280** and **Controller animate to top** to watch both lists move together, since they share the `"demo-scroll"` controller id. Then press **ScrollToTop (primary)** to see only the left, primary list animate back to the top. You can also scroll either list directly with the wheel, drag, or scrollbar.

## Minimal example

```rust
use bevy::ecs::message::MessageWriter;
use bevy::prelude::*;
use bevy_ui_foundation::*;

fn spawn_and_drive(
    mut commands: Commands,
    mut scroll: MessageWriter<ScrollTo>,
    mut pages: MessageWriter<ScrollToPage>,
    mut top: MessageWriter<ScrollToTop>,
) {
    let view = ScrollView::vertical()
        .controller("main")
        .primary(true)
        .child(SizedBox::from_size(320.0, 1600.0))
        .spawn_into(&mut commands, None);

    let handle = ScrollHandle::new(view);
    jump_scroll_to(&mut scroll, handle, Vec2::new(0.0, 400.0));
    animate_scroll_to(
        &mut scroll,
        handle,
        Vec2::new(0.0, 80.0),
        0.25,
        EasingCurve::EaseOut,
    );
    top.write(ScrollToTop::scoped(view));

    let controller = ScrollControllerHandle::new("main");
    controller.jump_to_page(&mut pages, 0.0);
}
```
