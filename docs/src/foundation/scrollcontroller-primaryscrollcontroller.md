# ScrollController & PrimaryScrollController

Programmatic scrolling here is message-driven and entity-based. Use a controller when several views must scroll together, or a handle when only one view must move.

## Usage

Target one view with `ScrollHandle::new(view)`, a copyable reference to one view entity. Send `jump_scroll_to` or `animate_scroll_to` through a `ScrollTo` writer. The scroll sync pass consumes the message.

Group views with a named controller. `ScrollControllerHandle::new("main")` names a `ControllerId`, and `ScrollView::controller("main")` attaches a view to it. The attach inserts `ScrollControllerMembership` and reconciles into `ScrollControllerRegistry`.

Mark one view as the primary target with `.primary(true)`. This adds `PrimaryScrollView`. Send `ScrollToTop::all()` for every in-scope primary view, or `ScrollToTop::scoped(entity)` for one view.

## Options

| Method | Effect |
| --- | --- |
| `jump_scroll_to(...)` | Writes `ScrollTo` to jump one view to a target offset. |
| `animate_scroll_to(...)` | Writes `ScrollTo` to animate one view over a duration. |
| `ScrollViewState::jump_to` | Applies an unclamped `forcePixels`-style target, then settles ballistically. |
| `jump_to_without_settling` | Keeps the raw offset without settling. |
| `animate_to` | Interpolates over a duration and an `EasingCurve`. |
| `next_page` / `previous_page` | Move by one page through controller fan-out. |
| `ScrollToTop::all()` | Animates in-scope primary views to the top. |
| `ScrollToTop::scoped(entity)` | Animates one primary view to the top. |

Completion of `animate_to` is reported through `ScrollAnimationCompleted`.

## Behaviour

`ScrollToController` and `ScrollToPage` fan out to every attached view. They use `jump_to`, `animate_to`, `next_page`, and `previous_page`. On the state itself, an out-of-range `jump_to` returns inside the legal range under clamping, because the jump settles ballistically.

`PrimaryScrollController` is an app-wide fallback target. A pane can shadow it with `PrimaryScrollControllerComponent`. In the demo, the panel carries `PrimaryScrollControllerComponent::controller("demo-scroll")` for two `200 px`-tall lists that share the controller id `"demo-scroll"`.

## Accessibility

Roots expose AccessKit scroll actions and value semantics. Keyboard scrolling shares the same state as programmatic scrolling, so both paths report the same values.

## Limitations

- There is no controller object holding a world.
- An animation aborted at a clamping boundary reports `completed: false`.
- Controller requests addressed to a controller with no attached views are dropped.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-scrollcontroller-primaryscrollcontroller" title="ScrollController & PrimaryScrollController interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-scrollcontroller-primaryscrollcontroller)

## Try it

- Press **Controller jump to 280** to drive both lists to `280 px` at once. Both lists share the `"demo-scroll"` controller id.
- Press **Controller animate to top** to animate both lists to the top over `0.3 s`.
- Press **ScrollToTop (primary)** to animate only the left, primary list to the top.
- Scroll either list directly with the wheel, a drag, or the scrollbar.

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
